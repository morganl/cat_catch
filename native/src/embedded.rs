use std::fs;
use std::io::{self, BufWriter, Write};
use std::path::Path;

use flate2::read::GzDecoder;

pub const BUNDLE_ID: &str = "1.0.0";

const FFMPEG_GZ: &[u8] = include_bytes!("../vendor/ffmpeg.exe.gz");
const FFPROBE_GZ: &[u8] = include_bytes!("../vendor/ffprobe.exe.gz");
const YTDLP_GZ: &[u8] = include_bytes!("../vendor/yt-dlp.exe.gz");

fn tool_blobs() -> [(&'static str, &'static [u8], u64); 3] {
    [
        ("ffmpeg.exe", FFMPEG_GZ, 105_423_872),
        ("ffprobe.exe", FFPROBE_GZ, 105_221_120),
        ("yt-dlp.exe", YTDLP_GZ, 23_575_744),
    ]
}

fn extract_one(name: &str, blob: &[u8], expected: u64, dest_dir: &Path) -> Result<(), String> {
    let final_path = dest_dir.join(name);
    if let Ok(meta) = fs::metadata(&final_path) {
        if meta.len() == expected {
            return Ok(());
        }
    }
    let tmp = dest_dir.join(format!("{name}.tmp"));
    let mut decoder = GzDecoder::new(blob);
    let file = fs::File::create(&tmp).map_err(|e| format!("释放 {name} 失败：{e}"))?;
    let mut writer = BufWriter::with_capacity(1024 * 1024, file);
    io::copy(&mut decoder, &mut writer).map_err(|e| format!("解压 {name} 失败：{e}"))?;
    writer.flush().map_err(|e| format!("写入 {name} 失败：{e}"))?;
    drop(writer);
    let size = fs::metadata(&tmp).map(|m| m.len()).unwrap_or(0);
    if size != expected {
        let _ = fs::remove_file(&tmp);
        return Err(format!("{name} 校验失败：{size} != {expected}"));
    }
    if final_path.exists() {
        let _ = fs::remove_file(&final_path);
    }
    fs::rename(&tmp, &final_path).map_err(|e| format!("安装 {name} 失败：{e}"))?;
    Ok(())
}

/// 把内嵌的 ffmpeg / ffprobe / yt-dlp 释放到指定目录（已释放且完整时跳过）
pub fn ensure_extracted(dest_dir: &Path) -> Result<(), String> {
    let marker = dest_dir.join(".bundle");
    let complete = tool_blobs().iter().all(|(name, _, expected)| {
        fs::metadata(dest_dir.join(name))
            .map(|m| m.len() == *expected)
            .unwrap_or(false)
    });
    if complete {
        if let Ok(s) = fs::read_to_string(&marker) {
            if s.trim() == BUNDLE_ID {
                return Ok(());
            }
        }
    }
    fs::create_dir_all(dest_dir).map_err(|e| format!("无法创建工具目录 {}：{e}", dest_dir.display()))?;
    for (name, blob, expected) in tool_blobs() {
        extract_one(name, blob, expected, dest_dir)?;
    }
    let _ = fs::write(&marker, BUNDLE_ID);
    Ok(())
}
