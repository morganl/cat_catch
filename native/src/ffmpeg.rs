use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::media::{MergeResult, ProbeFile, BROWSER_UA};
use crate::paths::{hide, register_pid, Running, CANCELED};

const MEDIA_EXTS: &[&str] = &[
    "m4s", "mp4", "m4a", "mp3", "webm", "mkv", "flv", "ts", "mov", "aac", "wav", "ogg", "opus",
];

pub fn expand_inputs(paths: &[String]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for p in paths {
        let path = PathBuf::from(p);
        if path.is_dir() {
            if let Ok(rd) = std::fs::read_dir(&path) {
                let mut files: Vec<PathBuf> = rd
                    .filter_map(|e| e.ok().map(|e| e.path()))
                    .filter(|p| {
                        p.is_file()
                            && p.extension()
                                .and_then(|e| e.to_str())
                                .map(|e| MEDIA_EXTS.contains(&e.to_lowercase().as_str()))
                                .unwrap_or(false)
                    })
                    .collect();
                files.sort();
                out.extend(files);
            }
        } else if path.is_file() {
            out.push(path);
        }
    }
    out
}

pub fn probe_streams(ffprobe: &Path, path: &Path) -> (bool, bool) {
    let mut cmd = Command::new(ffprobe);
    cmd.args(["-v", "error", "-show_entries", "stream=codec_type", "-of", "csv=p=0"])
        .arg("--")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    hide(&mut cmd);
    let mut has_video = false;
    let mut has_audio = false;
    if let Ok(o) = cmd.output() {
        for line in String::from_utf8_lossy(&o.stdout).lines() {
            match line.trim() {
                "video" => has_video = true,
                "audio" => has_audio = true,
                _ => {}
            }
        }
    }
    (has_video, has_audio)
}

pub fn probe_files(ffprobe: &Path, paths: &[String]) -> Vec<ProbeFile> {
    expand_inputs(paths)
        .into_iter()
        .map(|p| {
            let (has_video, has_audio) = probe_streams(ffprobe, &p);
            ProbeFile {
                name: p
                    .file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                size: std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0),
                path: p.display().to_string(),
                has_video,
                has_audio,
                is_media: has_video || has_audio,
            }
        })
        .collect()
}

pub fn merge_files(
    ffmpeg: &Path,
    ffprobe: &Path,
    paths: &[String],
) -> Result<MergeResult, String> {
    let files = expand_inputs(paths);
    if files.is_empty() {
        return Err("没有找到可处理的媒体文件".to_string());
    }
    let probed: Vec<(PathBuf, bool, bool)> = files
        .into_iter()
        .map(|f| {
            let (v, a) = probe_streams(ffprobe, &f);
            (f, v, a)
        })
        .collect();

    let mut video: Option<&PathBuf> = None;
    let mut video_has_audio = false;
    let mut audio: Option<&PathBuf> = None;
    for (f, v, a) in &probed {
        if *v && video.is_none() {
            video = Some(f);
            video_has_audio = *a;
        } else if *a && !*v && audio.is_none() {
            audio = Some(f);
        }
    }
    let video = video.ok_or_else(|| "没有在所选文件里找到视频轨".to_string())?;
    let stem = video
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "output".to_string());
    let out = video
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(format!("{stem}_合并.mp4"));

    let mut cmd = Command::new(ffmpeg);
    cmd.args(["-y", "-hide_banner", "-loglevel", "error"]);
    if video_has_audio || audio.is_none() {
        cmd.arg("-i").arg(video);
        cmd.args(["-map", "0:v:0", "-map", "0:a?", "-c", "copy"]);
    } else {
        let audio = audio.unwrap();
        cmd.arg("-i").arg(video).arg("-i").arg(audio);
        cmd.args(["-map", "0:v:0", "-map", "1:a:0", "-c", "copy"]);
    }
    cmd.arg(&out)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    hide(&mut cmd);
    let output = cmd.output().map_err(|e| format!("启动 ffmpeg 失败：{e}"))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        let tail = err
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("合并失败")
            .trim()
            .to_string();
        return Err(format!("合并失败：{tail}"));
    }
    let size = std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
    Ok(MergeResult {
        output: out.display().to_string(),
        size,
    })
}

#[allow(clippy::too_many_arguments)]
pub async fn download_direct(
    ffmpeg: &Path,
    urls: &[String],
    dest: &Path,
    duration: Option<f64>,
    audio_only: bool,
    running: &Arc<Mutex<HashMap<String, Running>>>,
    job_id: &str,
    cancel: &Arc<AtomicBool>,
    mut on_progress: impl FnMut(u64, f64, f64),
) -> Result<(), String> {
    let mut last_err = String::new();
    for url in urls {
        if cancel.load(Ordering::SeqCst) {
            return Err(CANCELED.to_string());
        }
        let _ = std::fs::remove_file(dest);
        let mut cmd = tokio::process::Command::new(ffmpeg);
        cmd.args([
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-progress",
            "pipe:1",
            "-nostats",
            "-headers",
            "Referer: https://www.douyin.com/\r\n",
            "-user_agent",
            BROWSER_UA,
            "-i",
        ])
        .arg(url);
        if audio_only {
            cmd.args(["-vn", "-c:a", "libmp3lame", "-q:a", "0"]);
        } else {
            cmd.args(["-c", "copy", "-movflags", "+faststart"]);
        }
        cmd.arg(dest)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        cmd.creation_flags(0x0800_0000);

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => return Err(format!("启动 ffmpeg 失败：{e}")),
        };
        register_pid(running, job_id, child.id().unwrap_or(0), cancel);

        let stdout = child.stdout.take().ok_or("无法读取 ffmpeg 输出")?;
        let stderr = child.stderr.take().ok_or("无法读取 ffmpeg 错误输出")?;
        let stderr_task = tokio::spawn(async move {
            use tokio::io::AsyncReadExt;
            let mut r = stderr;
            let mut buf = Vec::new();
            let _ = r.read_to_end(&mut buf).await;
            let s = String::from_utf8_lossy(&buf).into_owned();
            s
        });

        use tokio::io::{AsyncBufReadExt, BufReader};
        let mut lines = BufReader::new(stdout).lines();
        let mut out_us: i64 = 0;
        let mut out_ms: i64 = 0;
        let mut total_size: u64 = 0;
        let mut last_t = Instant::now();
        let mut last_bytes: u64 = 0;
        let mut speed: f64 = 0.0;
        loop {
            match lines.next_line().await {
                Ok(Some(line)) => {
                    let l = line.trim();
                    if let Some(v) = l.strip_prefix("out_time_us=") {
                        if let Ok(n) = v.trim().parse::<i64>() {
                            out_us = n;
                        }
                    } else if let Some(v) = l.strip_prefix("out_time_ms=") {
                        if let Ok(n) = v.trim().parse::<i64>() {
                            out_ms = n;
                        }
                    } else if let Some(v) = l.strip_prefix("total_size=") {
                        if let Ok(n) = v.trim().parse::<u64>() {
                            total_size = n;
                        }
                    } else if l.starts_with("progress=") {
                        let now = Instant::now();
                        let dt = now.duration_since(last_t).as_secs_f64();
                        if dt >= 0.2 {
                            if total_size >= last_bytes {
                                speed = (total_size - last_bytes) as f64 / dt;
                            }
                            last_t = now;
                            last_bytes = total_size;
                        }
                        let used_us = if out_us > 0 { out_us } else { out_ms };
                        let percent = match duration {
                            Some(d) if d > 0.0 => {
                                ((used_us.max(0) as f64 / 1_000_000.0) / d * 100.0)
                                    .clamp(0.0, 100.0)
                            }
                            _ => -1.0,
                        };
                        on_progress(total_size, percent, speed);
                    }
                }
                Ok(None) => break,
                Err(_) => break,
            }
        }
        let status = match child.wait().await {
            Ok(s) => s,
            Err(e) => return Err(format!("等待 ffmpeg 失败：{e}")),
        };
        let err_text = stderr_task.await.unwrap_or_default();
        if cancel.load(Ordering::SeqCst) {
            let _ = std::fs::remove_file(dest);
            return Err(CANCELED.to_string());
        }
        if status.success() {
            return Ok(());
        }
        let _ = std::fs::remove_file(dest);
        last_err = if err_text.trim().is_empty() {
            format!("ffmpeg 退出码 {}", status.code().unwrap_or(-1))
        } else {
            err_text
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("ffmpeg 下载失败")
                .trim()
                .to_string()
        };
    }
    Err(if last_err.is_empty() {
        "下载失败".to_string()
    } else {
        last_err
    })
}
