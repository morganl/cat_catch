use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use serde_json::Value;

use crate::media::{FormatOption, MediaItem, Prefs};
use crate::paths::{register_pid, Running, CANCELED};

pub fn cookie_args(prefs: &Prefs) -> Vec<String> {
    let f = prefs.cookies_file.trim();
    if !f.is_empty() && Path::new(f).is_file() {
        return vec!["--cookies".to_string(), f.to_string()];
    }
    if prefs.use_edge_cookies {
        return vec!["--cookies-from-browser".to_string(), "edge".to_string()];
    }
    Vec::new()
}

/// 下载时的登录尝试顺序：cookies.txt → Edge 登录信息 → 不登录（与 download.ps1 一致）
pub fn cookie_attempts(prefs: &Prefs) -> Vec<(Vec<String>, String)> {
    let mut out: Vec<(Vec<String>, String)> = Vec::new();
    let f = prefs.cookies_file.trim();
    if !f.is_empty() && Path::new(f).is_file() {
        out.push((vec!["--cookies".to_string(), f.to_string()], "cookies.txt".to_string()));
    }
    if prefs.use_edge_cookies {
        out.push((
            vec!["--cookies-from-browser".to_string(), "edge".to_string()],
            "Edge 登录信息".to_string(),
        ));
    }
    out.push((Vec::new(), "无登录".to_string()));
    out
}

fn platform_info(extractor: &str, url: &str) -> (String, String) {
    let l = format!("{} {}", extractor, url).to_lowercase();
    let table: &[(&str, &str, &str)] = &[
        ("douyin", "douyin", "抖音"),
        ("bilibili", "bilibili", "哔哩哔哩"),
        ("bili", "bilibili", "哔哩哔哩"),
        ("youtube", "youtube", "YouTube"),
        ("tiktok", "tiktok", "TikTok"),
        ("kuaishou", "kuaishou", "快手"),
        ("xiaohongshu", "xiaohongshu", "小红书"),
        ("twitter", "twitter", "X / Twitter"),
        ("instagram", "instagram", "Instagram"),
        ("weibo", "weibo", "微博"),
        ("vimeo", "vimeo", "Vimeo"),
        ("reddit", "reddit", "Reddit"),
        ("facebook", "facebook", "Facebook"),
        ("twitch", "twitch", "Twitch"),
        ("pinterest", "pinterest", "Pinterest"),
        ("threads", "threads", "Threads"),
        ("linkedin", "linkedin", "LinkedIn"),
        ("dailymotion", "dailymotion", "Dailymotion"),
        ("soundcloud", "soundcloud", "SoundCloud"),
    ];
    for (needle, key, name) in table {
        if l.contains(needle) {
            return ((*key).to_string(), (*name).to_string());
        }
    }
    let name = if extractor.trim().is_empty() {
        "其他".to_string()
    } else {
        extractor.trim().to_string()
    };
    ("other".to_string(), name)
}

fn build_item(info: &Value, original_url: &str) -> MediaItem {
    let id = match info.get("id") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => "video".to_string(),
    };
    let title = info
        .get("title")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .or_else(|| info.get("fulltitle").and_then(Value::as_str))
        .unwrap_or(&id)
        .trim()
        .to_string();
    let author = ["uploader", "channel", "creator", "uploader_id"]
        .iter()
        .find_map(|k| info.get(*k).and_then(Value::as_str))
        .unwrap_or("")
        .to_string();
    let cover = info
        .get("thumbnail")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let duration = info.get("duration").and_then(Value::as_f64);
    let page_url = info
        .get("webpage_url")
        .and_then(Value::as_str)
        .unwrap_or(original_url)
        .to_string();
    let extractor = info
        .get("extractor_key")
        .and_then(Value::as_str)
        .or_else(|| info.get("extractor").and_then(Value::as_str))
        .unwrap_or("");
    let (platform, platform_name) = platform_info(extractor, original_url);

    let mut best: BTreeMap<u32, (String, f64)> = BTreeMap::new();
    if let Some(formats) = info.get("formats").and_then(Value::as_array) {
        for f in formats {
            let height = f.get("height").and_then(Value::as_u64).unwrap_or(0) as u32;
            if height == 0 {
                continue;
            }
            let vcodec = f.get("vcodec").and_then(Value::as_str).unwrap_or("none");
            if vcodec == "none" {
                continue;
            }
            let fid = match f.get("format_id") {
                Some(Value::String(s)) => s.clone(),
                Some(Value::Number(n)) => n.to_string(),
                _ => continue,
            };
            let tbr = f.get("tbr").and_then(Value::as_f64).unwrap_or(0.0);
            let entry = best.entry(height).or_insert_with(|| (fid.clone(), -1.0));
            if tbr > entry.1 {
                *entry = (fid, tbr);
            }
        }
    }
    let formats: Vec<FormatOption> = best
        .into_iter()
        .rev()
        .map(|(h, (fid, _))| FormatOption {
            id: fid,
            label: format!("{h}P"),
            height: Some(h),
        })
        .collect();
    let filesize = info
        .get("filesize")
        .and_then(Value::as_u64)
        .or_else(|| info.get("filesize_approx").and_then(Value::as_u64));

    MediaItem {
        key: id,
        platform,
        platform_name,
        title,
        author,
        cover,
        duration,
        page_url,
        formats,
        direct_urls: Vec::new(),
        filesize,
    }
}

fn hide_tokio(cmd: &mut tokio::process::Command) {
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
}

pub async fn probe(ytdlp: &Path, url: &str, cookies: &[String]) -> Result<MediaItem, String> {
    if !ytdlp.is_file() {
        return Err(format!(
            "缺少 yt-dlp.exe 工具（{}），请重新获取完整的 cat_catch.exe",
            ytdlp.display()
        ));
    }
    let mut cmd = tokio::process::Command::new(ytdlp);
    cmd.args(["--no-playlist", "--no-warnings", "-J"])
        .args(cookies)
        .arg("--")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    hide_tokio(&mut cmd);
    let out = tokio::time::timeout(Duration::from_secs(75), cmd.output())
        .await
        .map_err(|_| "解析超时（75 秒）".to_string())?
        .map_err(|e| format!("启动 yt-dlp 失败：{e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let line = err
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("yt-dlp 解析失败")
            .trim()
            .to_string();
        let clean = line.strip_prefix("ERROR: ").unwrap_or(&line).to_string();
        return Err(clean);
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let mut info: Value = stdout
        .lines()
        .filter(|l| l.trim_start().starts_with('{'))
        .find_map(|l| serde_json::from_str(l).ok())
        .ok_or_else(|| "yt-dlp 没有返回有效信息".to_string())?;
    // 播放列表 / 合集：取第一个包含 formats 的条目
    if info.get("formats").and_then(Value::as_array).map(|a| a.is_empty()).unwrap_or(true) {
        if let Some(entries) = info.get("entries").and_then(Value::as_array) {
            if let Some(first) = entries.iter().find(|e| {
                e.get("formats")
                    .and_then(Value::as_array)
                    .map(|a| !a.is_empty())
                    .unwrap_or(false)
            }) {
                info = first.clone();
            }
        }
    }
    Ok(build_item(&info, url))
}

fn parse_num(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() || t == "NA" || t == "None" || t == "null" {
        return None;
    }
    t.parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0)
}

fn build_args(
    ffmpeg_dir: &Path,
    out_dir: &Path,
    prefs: &Prefs,
    item: &MediaItem,
    mode: &str,
    format_id: Option<&str>,
    cookies: &[String],
) -> Vec<String> {
    let mut args: Vec<String> = vec![
        "--no-playlist".into(),
        "--newline".into(),
        "--progress".into(),
        "--progress-template".into(),
        "download:__PROG__%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s".into(),
        "--ffmpeg-location".into(),
        ffmpeg_dir.display().to_string(),
        "-P".into(),
        out_dir.display().to_string(),
        "-o".into(),
        "%(title).80B [%(id)s].%(ext)s".into(),
        "--windows-filenames".into(),
    ];
    if mode == "audio" {
        args.extend(
            ["-x", "--audio-format", "mp3", "--audio-quality", "0"]
                .iter()
                .map(|s| s.to_string()),
        );
    } else {
        if let Some(fid) = format_id.filter(|s| !s.is_empty()) {
            args.push("-f".into());
            args.push(format!("{fid}+bestaudio/{fid}"));
        } else {
            args.push("-f".into());
            args.push("bv*+ba/b".into());
            if prefs.prefer_h264 {
                args.push("-S".into());
                args.push("vcodec:h264".into());
            }
        }
        args.push("--merge-output-format".into());
        args.push("mp4".into());
    }
    args.extend(cookies.iter().cloned());
    args.push("--".into());
    args.push(item.page_url.clone());
    args
}

fn find_result(
    out_dir: &Path,
    item_id: &str,
    merged: &Option<String>,
    audio_dest: &Option<String>,
    dest: &Option<String>,
    start: SystemTime,
) -> Option<PathBuf> {
    for cand in [merged, audio_dest, dest].into_iter().flatten() {
        let p = PathBuf::from(cand);
        if p.is_file() {
            return Some(p);
        }
    }
    let tag = format!("[{}]", item_id);
    let mut best: Option<(SystemTime, bool, PathBuf)> = None;
    if let Ok(rd) = std::fs::read_dir(out_dir) {
        for e in rd.flatten() {
            let p = e.path();
            if !p.is_file() {
                continue;
            }
            let Ok(meta) = e.metadata() else { continue };
            let Ok(modified) = meta.modified() else { continue };
            if modified < start {
                continue;
            }
            let name = p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            if name.ends_with(".part") || name.ends_with(".ytdl") {
                continue;
            }
            let has_tag = name.contains(&tag);
            match &best {
                None => best = Some((modified, has_tag, p)),
                Some((bt, btag, _)) => {
                    if (has_tag && !*btag) || (has_tag == *btag && modified > *bt) {
                        best = Some((modified, has_tag, p));
                    }
                }
            }
        }
    }
    best.map(|(_, _, p)| p)
}

#[allow(clippy::too_many_arguments)]
pub async fn download(
    ytdlp: &Path,
    ffmpeg_dir: &Path,
    prefs: &Prefs,
    out_dir: &Path,
    item: &MediaItem,
    mode: &str,
    format_id: Option<&str>,
    cookies: &[String],
    running: &Arc<Mutex<HashMap<String, Running>>>,
    job_id: &str,
    cancel: &Arc<AtomicBool>,
    mut on_progress: impl FnMut(u64, u64, f64, f64, Option<f64>),
) -> Result<PathBuf, String> {
    let start = SystemTime::now() - Duration::from_secs(3);
    let args = build_args(ffmpeg_dir, out_dir, prefs, item, mode, format_id, cookies);
    let mut cmd = tokio::process::Command::new(ytdlp);
    cmd.args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    hide_tokio(&mut cmd);
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("启动 yt-dlp 失败：{e}"))?;
    register_pid(running, job_id, child.id().unwrap_or(0), cancel);

    let stdout = child.stdout.take().ok_or("无法读取 yt-dlp 输出")?;
    let stderr = child.stderr.take().ok_or("无法读取 yt-dlp 错误输出")?;
    let stderr_task = tokio::spawn(async move {
        use tokio::io::AsyncReadExt;
        let mut r = stderr;
        let mut buf = Vec::new();
        let _ = r.read_to_end(&mut buf).await;
        String::from_utf8_lossy(&buf).into_owned()
    });

    use tokio::io::{AsyncBufReadExt, BufReader};
    let mut lines = BufReader::new(stdout).lines();
    let mut merged: Option<String> = None;
    let mut audio_dest: Option<String> = None;
    let mut dest: Option<String> = None;

    while let Ok(Some(line)) = lines.next_line().await {
        for part in line.split('\r') {
            let l = part.trim();
            if l.is_empty() {
                continue;
            }
            if let Some(rest) = l.strip_prefix("__PROG__") {
                let f: Vec<&str> = rest.split('|').collect();
                if f.len() >= 5 {
                    let downloaded = parse_num(f[0]).unwrap_or(0.0) as u64;
                    let total = parse_num(f[1])
                        .or_else(|| parse_num(f[2]))
                        .unwrap_or(0.0) as u64;
                    let speed = parse_num(f[3]).unwrap_or(0.0);
                    let eta = parse_num(f[4]);
                    let percent = if total > 0 {
                        downloaded as f64 / total as f64 * 100.0
                    } else {
                        -1.0
                    };
                    on_progress(downloaded, total, percent, speed, eta);
                }
            } else if let Some(idx) = l.find("Merging formats into \"") {
                let after = &l[idx + "Merging formats into \"".len()..];
                if let Some(end) = after.rfind('"') {
                    merged = Some(after[..end].to_string());
                }
            } else if let Some(rest) = l.strip_prefix("[ExtractAudio] Destination: ") {
                audio_dest = Some(rest.trim().to_string());
            } else if let Some(rest) = l.strip_prefix("[download] Destination: ") {
                dest = Some(rest.trim().to_string());
            } else if l.starts_with("[download] ") && l.ends_with(" has already been downloaded") {
                let p = &l["[download] ".len()..l.len() - " has already been downloaded".len()];
                dest = Some(p.trim().to_string());
            }
        }
    }

    let status = child
        .wait()
        .await
        .map_err(|e| format!("等待 yt-dlp 失败：{e}"))?;
    let err_text = stderr_task.await.unwrap_or_default();

    if cancel.load(Ordering::SeqCst) {
        return Err(CANCELED.to_string());
    }
    if !status.success() {
        let line = err_text
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("yt-dlp 下载失败")
            .trim()
            .to_string();
        let clean = line.strip_prefix("ERROR: ").unwrap_or(&line).to_string();
        return Err(clean);
    }
    find_result(out_dir, &item.key, &merged, &audio_dest, &dest, start)
        .ok_or_else(|| "下载完成但未找到输出文件".to_string())
}
