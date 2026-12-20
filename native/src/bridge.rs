use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use base64::Engine;
use futures_util::StreamExt;
use tauri::{AppHandle, State};
use uuid::Uuid;

use crate::douyin;
use crate::ffmpeg;
use crate::jobs;
use crate::media::*;
use crate::paths::{self, Running};
use crate::ytdlp;
use crate::AppState;

#[tauri::command]
pub fn app_meta(state: State<AppState>) -> AppMeta {
    state.meta.clone()
}

#[tauri::command]
pub fn prefs_load(state: State<AppState>) -> Prefs {
    state.current_prefs()
}

#[tauri::command]
pub fn prefs_save(state: State<AppState>, prefs: Prefs) -> Result<Prefs, String> {
    state.save_prefs(prefs)
}

#[tauri::command]
pub async fn resolve_links(
    state: State<'_, AppState>,
    urls: Vec<String>,
) -> Result<Vec<ResolveResult>, String> {
    let ctx = state.inner().clone();
    let clean: Vec<String> = urls
        .into_iter()
        .map(|u| u.trim().to_string())
        .filter(|u| !u.is_empty())
        .collect();
    let total = clean.len();
    if total == 0 {
        return Ok(Vec::new());
    }
    let mut ordered: Vec<Option<ResolveResult>> = (0..total).map(|_| None).collect();

    // 非抖音：并发调用 yt-dlp 解析
    let prefs = ctx.current_prefs();
    let cookies = ytdlp::cookie_args(&prefs);
    let yt_jobs: Vec<(usize, String)> = clean
        .iter()
        .enumerate()
        .filter(|(_, u)| !douyin::is_douyin(u))
        .map(|(i, u)| (i, u.clone()))
        .collect();
    if !yt_jobs.is_empty() {
        let futs: Vec<_> = yt_jobs
            .iter()
            .map(|(i, u)| {
                let i = *i;
                let u = u.clone();
                let cookies = cookies.clone();
                let ytdlp_bin = ctx.ytdlp.clone();
                async move {
                    let rr = match ytdlp::probe(&ytdlp_bin, &u, &cookies).await {
                        Ok(item) => ResolveResult {
                            url: u.clone(),
                            ok: true,
                            item: Some(item),
                            error: None,
                        },
                        Err(e) => ResolveResult {
                            url: u.clone(),
                            ok: false,
                            item: None,
                            error: Some(e),
                        },
                    };
                    (i, rr)
                }
            })
            .collect();
        let results: Vec<(usize, ResolveResult)> =
            futures_util::stream::iter(futs).buffer_unordered(3).collect().await;
        for (i, rr) in results {
            ordered[i] = Some(rr);
        }
    }

    // 抖音：沿用 douyin_dl_tool 方案（无头 Edge + CDP 抓真实播放地址）
    let dy_jobs: Vec<(usize, String)> = clean
        .iter()
        .enumerate()
        .filter(|(_, u)| douyin::is_douyin(u))
        .map(|(i, u)| (i, u.clone()))
        .collect();
    if !dy_jobs.is_empty() {
        let prepared: Vec<(usize, String, Result<(String, String), String>)> =
            futures_util::future::join_all(dy_jobs.iter().map(|(i, u)| {
                let i = *i;
                let u = u.clone();
                let client = ctx.client.clone();
                async move {
                    let r = douyin::resolve_id(&client, &u).await;
                    (i, u, r)
                }
            }))
            .await;

        let mut tasks: Vec<(usize, String, String, String)> = Vec::new();
        for (i, u, r) in prepared {
            match r {
                Ok((id, page)) => tasks.push((i, u, id, page)),
                Err(e) => {
                    ordered[i] = Some(ResolveResult {
                        url: u,
                        ok: false,
                        item: None,
                        error: Some(e),
                    })
                }
            }
        }

        match &ctx.edge {
            None => {
                for (i, u, _, _) in tasks {
                    ordered[i] = Some(ResolveResult {
                        url: u,
                        ok: false,
                        item: None,
                        error: Some("未找到 Microsoft Edge，无法解析抖音链接".to_string()),
                    });
                }
            }
            Some(edge) => {
                if !tasks.is_empty() {
                    let edge_bin = edge.clone();
                    let captures: Vec<(String, String)> = tasks
                        .iter()
                        .map(|(_, _, id, page)| (id.clone(), page.clone()))
                        .collect();
                    let results = tauri::async_runtime::spawn_blocking(move || {
                        douyin::capture_many(&edge_bin, &captures)
                    })
                    .await
                    .map_err(|e| format!("抖音解析线程异常：{e}"))?;
                    for ((i, u, _, _), r) in tasks.into_iter().zip(results.into_iter()) {
                        ordered[i] = Some(match r {
                            Ok(item) => ResolveResult {
                                url: u,
                                ok: true,
                                item: Some(item),
                                error: None,
                            },
                            Err(e) => ResolveResult {
                                url: u,
                                ok: false,
                                item: None,
                                error: Some(e),
                            },
                        });
                    }
                }
            }
        }
    }

    Ok(ordered.into_iter().flatten().collect())
}

#[tauri::command]
pub fn download_start(
    app: AppHandle,
    state: State<AppState>,
    req: DownloadRequest,
) -> Result<JobEvent, String> {
    let ctx = state.inner().clone();
    let job_id: String = Uuid::new_v4().simple().to_string().chars().take(10).collect();
    let cancel = Arc::new(AtomicBool::new(false));
    ctx.running.lock().unwrap().insert(
        job_id.clone(),
        Running {
            pid: 0,
            canceled: cancel.clone(),
        },
    );
    let mode = if req.mode == "audio" { "audio" } else { "video" };
    let quality = if mode == "audio" {
        "MP3".to_string()
    } else if let Some(fid) = req.format_id.as_deref().filter(|s| !s.is_empty()) {
        req.item
            .formats
            .iter()
            .find(|f| f.id == fid)
            .map(|f| f.label.clone())
            .or_else(|| req.quality_label.clone())
            .unwrap_or_else(|| "指定画质".to_string())
    } else if req.item.platform == "douyin" {
        "原始画质".to_string()
    } else {
        "最高画质".to_string()
    };
    let initial = JobEvent {
        job_id: job_id.clone(),
        status: "queued".into(),
        percent: 0.0,
        downloaded: 0,
        total: 0,
        speed: 0.0,
        eta: None,
        message: Some("排队中".into()),
        file: None,
        title: req.item.title.clone(),
        author: req.item.author.clone(),
        platform: req.item.platform.clone(),
        platform_name: req.item.platform_name.clone(),
        mode: mode.to_string(),
        quality,
    };
    let app2 = app.clone();
    let ctx2 = ctx.clone();
    let job2 = job_id.clone();
    let cancel2 = cancel.clone();
    tauri::async_runtime::spawn(async move {
        jobs::run_job(app2, ctx2, job2, req, cancel2).await;
    });
    Ok(initial)
}

#[tauri::command]
pub fn cancel_job(state: State<AppState>, job_id: String) -> Result<(), String> {
    let map = state.running.lock().unwrap();
    if let Some(r) = map.get(&job_id) {
        r.canceled.store(true, Ordering::SeqCst);
        if r.pid != 0 {
            paths::kill_tree(r.pid);
        }
    }
    Ok(())
}

#[tauri::command]
pub fn history_load(state: State<AppState>) -> Vec<HistoryItem> {
    state.history()
}

#[tauri::command]
pub fn history_clear(state: State<AppState>) -> Result<(), String> {
    state.clear_history()
}

#[tauri::command]
pub fn history_remove(state: State<AppState>, id: String) -> Result<(), String> {
    state.remove_history(&id)
}

#[tauri::command]
pub async fn probe_files(
    state: State<'_, AppState>,
    paths: Vec<String>,
) -> Result<Vec<ProbeFile>, String> {
    let ffprobe = state.ffprobe.clone();
    tauri::async_runtime::spawn_blocking(move || ffmpeg::probe_files(&ffprobe, &paths))
        .await
        .map_err(|e| format!("探测线程异常：{e}"))
}

#[tauri::command]
pub async fn merge_files(
    state: State<'_, AppState>,
    paths: Vec<String>,
) -> Result<MergeResult, String> {
    let ffmpeg_bin = state.ffmpeg.clone();
    let ffprobe_bin = state.ffprobe.clone();
    tauri::async_runtime::spawn_blocking(move || {
        ffmpeg::merge_files(&ffmpeg_bin, &ffprobe_bin, &paths)
    })
    .await
    .map_err(|e| format!("合并线程异常：{e}"))?
}

#[tauri::command]
pub fn open_path(path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    if !p.exists() {
        return Err(format!("路径不存在：{path}"));
    }
    let mut cmd = Command::new("explorer.exe");
    if p.is_file() {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.raw_arg(format!("/select,\"{}\"", p.display()));
        }
        #[cfg(not(windows))]
        {
            cmd.arg(p.as_os_str());
        }
    } else {
        cmd.arg(p.as_os_str());
    }
    cmd.spawn().map_err(|e| format!("打开资源管理器失败：{e}"))?;
    Ok(())
}

#[tauri::command]
pub fn clipboard_read() -> String {
    let mut cmd = Command::new("powershell");
    cmd.args([
        "-NoProfile",
        "-Command",
        "[Console]::OutputEncoding=[System.Text.Encoding]::UTF8; Get-Clipboard -Raw",
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::null());
    paths::hide(&mut cmd);
    match cmd.output() {
        Ok(o) => String::from_utf8_lossy(&o.stdout)
            .trim_end_matches(['\r', '\n'])
            .to_string(),
        Err(_) => String::new(),
    }
}

#[tauri::command]
pub async fn fetch_thumb(
    state: State<'_, AppState>,
    url: String,
    referer: Option<String>,
) -> Result<String, String> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("无效的封面地址".to_string());
    }
    let mut rb = state
        .client
        .get(&url)
        .header(reqwest::header::USER_AGENT, BROWSER_UA)
        .header(reqwest::header::ACCEPT, "image/avif,image/webp,image/apng,image/*,*/*;q=0.8")
        .timeout(Duration::from_secs(12));
    if let Some(r) = referer.filter(|r| r.starts_with("http")) {
        rb = rb.header(reqwest::header::REFERER, r);
    }
    let resp = rb.send().await.map_err(|e| format!("封面加载失败：{e}"))?;
    if !resp.status().is_success() {
        return Err(format!("封面加载失败：HTTP {}", resp.status().as_u16()));
    }
    let ct = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("image/jpeg")
        .split(';')
        .next()
        .unwrap_or("image/jpeg")
        .trim()
        .to_string();
    let bytes = resp.bytes().await.map_err(|e| format!("封面读取失败：{e}"))?;
    if bytes.is_empty() {
        return Err("封面为空".to_string());
    }
    if bytes.len() > 8 * 1024 * 1024 {
        return Err("封面过大".to_string());
    }
    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Ok(format!("data:{ct};base64,{b64}"))
}
