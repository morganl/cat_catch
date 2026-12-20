use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const CANCELED: &str = "__canceled__";

pub fn hide(cmd: &mut Command) {
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
}

pub struct Running {
    pub pid: u32,
    pub canceled: Arc<AtomicBool>,
}

pub fn kill_tree(pid: u32) {
    if pid == 0 {
        return;
    }
    let mut cmd = Command::new("taskkill");
    cmd.args(["/PID", &pid.to_string(), "/T", "/F"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    hide(&mut cmd);
    let _ = cmd.status();
}

pub fn register_pid(
    running: &Arc<Mutex<HashMap<String, Running>>>,
    job_id: &str,
    pid: u32,
    cancel: &Arc<AtomicBool>,
) {
    if let Ok(mut map) = running.lock() {
        if let Some(r) = map.get_mut(job_id) {
            r.pid = pid;
        }
    }
    if cancel.load(Ordering::SeqCst) {
        kill_tree(pid);
    }
}

pub fn is_complete_bin(dir: &Path) -> bool {
    dir.join("ffmpeg.exe").is_file()
        && dir.join("ffprobe.exe").is_file()
        && dir.join("yt-dlp.exe").is_file()
}

pub fn resolve_bin_dir(app: &tauri::AppHandle, data_dir: &Path) -> PathBuf {
    use tauri::Manager;

    if let Ok(v) = std::env::var("CAT_CATCH_BIN_DIR") {
        let p = PathBuf::from(v);
        if is_complete_bin(&p) {
            return p;
        }
    }

    // 优先使用 exe 旁边（或项目内）已有的完整 bin 目录；否则释放内嵌工具，保证单 exe 可直接拷走运行
    let skip_external = std::env::var("CAT_CATCH_SKIP_EXTERNAL_BIN").is_ok();
    if !skip_external {
        let mut candidates: Vec<PathBuf> = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join("bin"));
                candidates.push(dir.to_path_buf());
                if let Some(project) = dir.parent().and_then(|p| p.parent()).and_then(|p| p.parent()) {
                    candidates.push(project.join("bin"));
                }
            }
        }
        if let Ok(cwd) = std::env::current_dir() {
            candidates.push(cwd.join("bin"));
        }
        if let Ok(res) = app.path().resource_dir() {
            candidates.push(res.join("bin"));
            candidates.push(res.join("_up_").join("bin"));
        }
        candidates.push(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("..")
                .join("bin"),
        );
        for c in &candidates {
            if is_complete_bin(c) {
                return c.clone();
            }
        }
    }

    let embedded_dir = data_dir.join("bin");
    if let Err(e) = crate::embedded::ensure_extracted(&embedded_dir) {
        eprintln!("cat_catch: {e}");
    }
    embedded_dir
}

pub fn find_edge() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(v) = std::env::var("EDGE_BIN") {
        candidates.push(PathBuf::from(v));
    }
    candidates.push(PathBuf::from(
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
    ));
    candidates.push(PathBuf::from(
        r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
    ));
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        candidates.push(
            PathBuf::from(local)
                .join("Microsoft")
                .join("Edge")
                .join("Application")
                .join("msedge.exe"),
        );
    }
    candidates.into_iter().find(|p| p.is_file())
}

pub fn tool_version(program: &Path, args: &[&str]) -> String {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    hide(&mut cmd);
    match cmd.output() {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout)
            .lines()
            .find(|l| !l.trim().is_empty())
            .map(|l| l.trim().to_string())
            .unwrap_or_else(|| "未知".to_string()),
        _ => "不可用".to_string(),
    }
}

pub fn ffmpeg_version(ffmpeg: &Path) -> String {
    let line = tool_version(ffmpeg, &["-version"]);
    let mut parts = line.split_whitespace();
    if parts.next() == Some("ffmpeg") && parts.next() == Some("version") {
        if let Some(v) = parts.next() {
            return v.to_string();
        }
    }
    line
}
