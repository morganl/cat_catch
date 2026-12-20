mod bridge;
mod douyin;
mod embedded;
mod ffmpeg;
mod jobs;
mod media;
mod paths;
mod vault;
mod ws;
mod ytdlp;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tauri::Manager;

use media::*;
use paths::Running;
use vault::Vault;

#[derive(Clone)]
pub struct AppState {
    pub vault: Vault,
    pub bin_dir: PathBuf,
    pub ffmpeg: PathBuf,
    pub ffprobe: PathBuf,
    pub ytdlp: PathBuf,
    pub edge: Option<PathBuf>,
    pub default_save_dir: PathBuf,
    pub meta: AppMeta,
    pub prefs: Arc<Mutex<Prefs>>,
    pub client: reqwest::Client,
    pub running: Arc<Mutex<HashMap<String, Running>>>,
    pub history_lock: Arc<Mutex<()>>,
}

impl AppState {
    pub fn current_prefs(&self) -> Prefs {
        self.prefs
            .lock()
            .map(|p| p.clone())
            .unwrap_or_default()
    }

    pub fn effective_save_dir(&self, prefs: &Prefs) -> PathBuf {
        let s = prefs.save_dir.trim();
        if s.is_empty() {
            self.default_save_dir.clone()
        } else {
            PathBuf::from(s)
        }
    }

    pub fn save_prefs(&self, prefs: Prefs) -> Result<Prefs, String> {
        let p = normalize_prefs(prefs);
        self.vault.write("prefs.json", &p)?;
        if let Ok(mut guard) = self.prefs.lock() {
            *guard = p.clone();
        }
        Ok(p)
    }

    pub fn history(&self) -> Vec<HistoryItem> {
        self.vault
            .read::<Vec<HistoryItem>>("history.json")
            .ok()
            .flatten()
            .unwrap_or_default()
    }

    pub fn add_history(&self, item: HistoryItem) {
        let _guard = self.history_lock.lock();
        let mut list = self.history();
        list.insert(0, item);
        list.truncate(200);
        let _ = self.vault.write("history.json", &list);
    }

    pub fn remove_history(&self, id: &str) -> Result<(), String> {
        let _guard = self.history_lock.lock();
        let mut list = self.history();
        list.retain(|h| h.id != id);
        self.vault.write("history.json", &list)
    }

    pub fn clear_history(&self) -> Result<(), String> {
        let _guard = self.history_lock.lock();
        self.vault.write("history.json", &Vec::<HistoryItem>::new())
    }
}

pub fn normalize_prefs(mut p: Prefs) -> Prefs {
    p.save_dir = p.save_dir.trim().to_string();
    p.cookies_file = p.cookies_file.trim().to_string();
    if !["best", "1080", "720"].contains(&p.default_quality.as_str()) {
        p.default_quality = "best".to_string();
    }
    p
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = match std::env::var_os("CAT_CATCH_DATA_DIR") {
                Some(v) => PathBuf::from(v),
                None => app.path().app_data_dir().map_err(|e| e.to_string())?,
            };
            let vault = Vault::new(data_dir.clone()).map_err(|e| e.to_string())?;
            let prefs = normalize_prefs(
                vault
                    .read::<Prefs>("prefs.json")
                    .ok()
                    .flatten()
                    .unwrap_or_default(),
            );
            let handle = app.handle().clone();
            let bin_dir = paths::resolve_bin_dir(&handle, &data_dir);
            let ffmpeg = bin_dir.join("ffmpeg.exe");
            let ffprobe = bin_dir.join("ffprobe.exe");
            let ytdlp = bin_dir.join("yt-dlp.exe");
            let edge = paths::find_edge();
            let default_save_dir = app
                .path()
                .download_dir()
                .unwrap_or_else(|_| std::env::temp_dir())
                .join("cat_catch");
            let meta = AppMeta {
                version: app.package_info().version.to_string(),
                data_dir: data_dir.display().to_string(),
                default_save_dir: default_save_dir.display().to_string(),
                bin_dir: bin_dir.display().to_string(),
                ytdlp_version: if ytdlp.is_file() {
                    paths::tool_version(&ytdlp, &["--version"])
                } else {
                    "未找到 yt-dlp.exe".to_string()
                },
                ffmpeg_version: if ffmpeg.is_file() {
                    paths::ffmpeg_version(&ffmpeg)
                } else {
                    "未找到 ffmpeg.exe".to_string()
                },
                edge_path: edge
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| "未找到 Microsoft Edge".to_string()),
            };
            let client = reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::limited(10))
                .build()
                .map_err(|e| e.to_string())?;
            app.manage(AppState {
                vault,
                bin_dir,
                ffmpeg,
                ffprobe,
                ytdlp,
                edge,
                default_save_dir,
                meta,
                prefs: Arc::new(Mutex::new(prefs)),
                client,
                running: Arc::new(Mutex::new(HashMap::new())),
                history_lock: Arc::new(Mutex::new(())),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            bridge::app_meta,
            bridge::prefs_load,
            bridge::prefs_save,
            bridge::resolve_links,
            bridge::download_start,
            bridge::cancel_job,
            bridge::history_load,
            bridge::history_clear,
            bridge::history_remove,
            bridge::probe_files,
            bridge::merge_files,
            bridge::open_path,
            bridge::clipboard_read,
            bridge::fetch_thumb
        ])
        .build(tauri::generate_context!())
        .expect("cat_catch 启动失败")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                if let Some(state) = app.try_state::<AppState>() {
                    if let Ok(map) = state.running.lock() {
                        for r in map.values() {
                            if r.pid != 0 {
                                paths::kill_tree(r.pid);
                            }
                        }
                    }
                }
            }
        });
}
