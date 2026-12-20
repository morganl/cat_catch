use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter};

use crate::ffmpeg;
use crate::media::*;
use crate::paths::CANCELED;
use crate::ytdlp;
use crate::AppState;

fn sanitize_name(s: &str, max: usize) -> String {
    let cleaned: String = s
        .chars()
        .map(|c| {
            if "\\/:*?\"<>|\r\n\t".contains(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let truncated: String = collapsed.chars().take(max).collect();
    let t = truncated.trim().to_string();
    if t.is_empty() {
        "video".to_string()
    } else {
        t
    }
}

fn file_stem(author: &str, title: &str) -> String {
    let a = author.trim();
    let t = title.trim();
    let joined = if a.is_empty() {
        t.to_string()
    } else {
        format!("{a}_{t}")
    };
    sanitize_name(&joined, 50)
}

fn unique_dest(dir: &Path, base: &str, id: &str, ext: &str) -> PathBuf {
    let mut dest = dir.join(format!("{base}.{ext}"));
    if dest.exists() {
        dest = dir.join(format!("{base}_{id}.{ext}"));
    }
    if dest.exists() {
        dest = dir.join(format!(
            "{base}_{id}_{}.{ext}",
            chrono::Local::now().format("%Y%m%d%H%M%S")
        ));
    }
    dest
}

pub async fn run_job(
    app: AppHandle,
    ctx: AppState,
    job_id: String,
    req: DownloadRequest,
    cancel: Arc<AtomicBool>,
) {
    let item = req.item.clone();
    let mode = if req.mode == "audio" { "audio" } else { "video" };
    let prefs = ctx.current_prefs();
    let out_dir = ctx.effective_save_dir(&prefs);
    let quality = if mode == "audio" {
        "MP3".to_string()
    } else if let Some(fid) = req.format_id.as_deref().filter(|s| !s.is_empty()) {
        item.formats
            .iter()
            .find(|f| f.id == fid)
            .map(|f| f.label.clone())
            .or_else(|| req.quality_label.clone())
            .unwrap_or_else(|| "指定画质".to_string())
    } else if item.platform == "douyin" {
        "原始画质".to_string()
    } else {
        "最高画质".to_string()
    };

    let base = JobEvent {
        job_id: job_id.clone(),
        status: "downloading".into(),
        percent: 0.0,
        downloaded: 0,
        total: 0,
        speed: 0.0,
        eta: None,
        message: Some("开始下载".into()),
        file: None,
        title: item.title.clone(),
        author: item.author.clone(),
        platform: item.platform.clone(),
        platform_name: item.platform_name.clone(),
        mode: mode.to_string(),
        quality: quality.clone(),
    };
    let _ = app.emit("job_update", &base);

    let res: Result<PathBuf, String> = if let Err(e) = std::fs::create_dir_all(&out_dir) {
        Err(format!("无法创建保存目录 {}：{e}", out_dir.display()))
    } else if item.platform == "douyin" && !ctx.ffmpeg.is_file() {
        Err(format!(
            "缺少 ffmpeg.exe 工具（{}），请重新获取完整的 cat_catch.exe",
            ctx.ffmpeg.display()
        ))
    } else if item.platform != "douyin" && !ctx.ytdlp.is_file() {
        Err(format!(
            "缺少 yt-dlp.exe 工具（{}），请重新获取完整的 cat_catch.exe",
            ctx.ytdlp.display()
        ))
    } else if item.platform == "douyin" {
        run_douyin(&app, &ctx, &job_id, &base, &item, &out_dir, mode == "audio", &cancel).await
    } else {
        run_ytdlp(
            &app,
            &ctx,
            &job_id,
            &base,
            &item,
            &out_dir,
            &prefs,
            mode,
            req.format_id.as_deref(),
            &cancel,
        )
        .await
    };

    match res {
        Ok(file) => {
            let size = std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
            ctx.add_history(HistoryItem {
                id: job_id.clone(),
                title: item.title.clone(),
                author: item.author.clone(),
                platform: item.platform.clone(),
                platform_name: item.platform_name.clone(),
                mode: mode.to_string(),
                quality: quality.clone(),
                file: file.display().to_string(),
                size,
                at: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
                status: "done".into(),
                error: None,
            });
            let mut ev = base.clone();
            ev.status = "done".into();
            ev.percent = 100.0;
            ev.downloaded = size;
            ev.total = size;
            ev.speed = 0.0;
            ev.eta = Some(0.0);
            ev.message = None;
            ev.file = Some(file.display().to_string());
            let _ = app.emit("job_update", &ev);
        }
        Err(e) if e == CANCELED => {
            let mut ev = base.clone();
            ev.status = "canceled".into();
            ev.message = Some("已取消".into());
            let _ = app.emit("job_update", &ev);
        }
        Err(e) => {
            let msg = e
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("下载失败")
                .trim()
                .to_string();
            ctx.add_history(HistoryItem {
                id: job_id.clone(),
                title: item.title.clone(),
                author: item.author.clone(),
                platform: item.platform.clone(),
                platform_name: item.platform_name.clone(),
                mode: mode.to_string(),
                quality: quality.clone(),
                file: String::new(),
                size: 0,
                at: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
                status: "error".into(),
                error: Some(msg.clone()),
            });
            let mut ev = base.clone();
            ev.status = "error".into();
            ev.message = Some(msg);
            let _ = app.emit("job_update", &ev);
        }
    }
    if let Ok(mut map) = ctx.running.lock() {
        map.remove(&job_id);
    }
}

async fn run_douyin(
    app: &AppHandle,
    ctx: &AppState,
    job_id: &str,
    base: &JobEvent,
    item: &MediaItem,
    out_dir: &Path,
    audio: bool,
    cancel: &Arc<AtomicBool>,
) -> Result<PathBuf, String> {
    if item.direct_urls.is_empty() {
        return Err("没有可用的播放地址，请重新解析链接".to_string());
    }
    let ext = if audio { "mp3" } else { "mp4" };
    let dest = unique_dest(out_dir, &file_stem(&item.author, &item.title), &item.key, ext);
    let mut last_err = String::new();
    let mut success = false;
    for url in &item.direct_urls {
        if cancel.load(Ordering::SeqCst) {
            return Err(CANCELED.to_string());
        }
        let mut last_emit = Instant::now() - Duration::from_secs(1);
        let urls = std::slice::from_ref(url);
        let r = ffmpeg::download_direct(
            &ctx.ffmpeg,
            urls,
            &dest,
            item.duration,
            audio,
            &ctx.running,
            job_id,
            cancel,
            |downloaded, percent, speed| {
                if last_emit.elapsed() >= Duration::from_millis(250) || percent >= 100.0 {
                    last_emit = Instant::now();
                    let mut ev = base.clone();
                    ev.downloaded = downloaded;
                    ev.total = downloaded;
                    ev.percent = if percent < 0.0 { 0.0 } else { percent };
                    ev.speed = speed;
                    ev.eta = None;
                    ev.message = None;
                    let _ = app.emit("job_update", &ev);
                }
            },
        )
        .await;
        match r {
            Ok(()) => {
                success = true;
                break;
            }
            Err(e) if e == CANCELED => return Err(CANCELED.to_string()),
            Err(e) => last_err = e,
        }
    }
    if success {
        Ok(dest)
    } else {
        Err(if last_err.is_empty() {
            "下载失败".to_string()
        } else {
            last_err
        })
    }
}

#[allow(clippy::too_many_arguments)]
async fn run_ytdlp(
    app: &AppHandle,
    ctx: &AppState,
    job_id: &str,
    base: &JobEvent,
    item: &MediaItem,
    out_dir: &Path,
    prefs: &Prefs,
    mode: &str,
    format_id: Option<&str>,
    cancel: &Arc<AtomicBool>,
) -> Result<PathBuf, String> {
    let attempts = ytdlp::cookie_attempts(prefs);
    let mut last_err = String::new();
    for (cargs, label) in &attempts {
        if cancel.load(Ordering::SeqCst) {
            return Err(CANCELED.to_string());
        }
        if attempts.len() > 1 {
            let mut note = base.clone();
            note.message = Some(format!("尝试使用 {label}"));
            let _ = app.emit("job_update", &note);
        }
        let mut last_emit = Instant::now() - Duration::from_secs(1);
        let r = ytdlp::download(
            &ctx.ytdlp,
            &ctx.bin_dir,
            prefs,
            out_dir,
            item,
            mode,
            format_id,
            cargs,
            &ctx.running,
            job_id,
            cancel,
            |downloaded, total, percent, speed, eta| {
                if last_emit.elapsed() >= Duration::from_millis(250) || percent >= 100.0 {
                    last_emit = Instant::now();
                    let mut ev = base.clone();
                    ev.downloaded = downloaded;
                    ev.total = total;
                    ev.percent = if percent < 0.0 { 0.0 } else { percent };
                    ev.speed = speed;
                    ev.eta = eta;
                    ev.message = None;
                    let _ = app.emit("job_update", &ev);
                }
            },
        )
        .await;
        match r {
            Ok(p) => return Ok(p),
            Err(e) if e == CANCELED => return Err(CANCELED.to_string()),
            Err(e) => last_err = e,
        }
    }
    Err(if last_err.is_empty() {
        "下载失败".to_string()
    } else {
        last_err
    })
}
