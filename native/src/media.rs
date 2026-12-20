use serde::{Deserialize, Serialize};

pub const BROWSER_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct FormatOption {
    pub id: String,
    pub label: String,
    pub height: Option<u32>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct MediaItem {
    pub key: String,
    pub platform: String,
    pub platform_name: String,
    pub title: String,
    pub author: String,
    pub cover: String,
    pub duration: Option<f64>,
    pub page_url: String,
    pub formats: Vec<FormatOption>,
    #[serde(default)]
    pub direct_urls: Vec<String>,
    #[serde(default)]
    pub filesize: Option<u64>,
}

#[derive(Serialize, Clone, Debug)]
pub struct ResolveResult {
    pub url: String,
    pub ok: bool,
    pub item: Option<MediaItem>,
    pub error: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Prefs {
    #[serde(default)]
    pub save_dir: String,
    #[serde(default = "default_true")]
    pub prefer_h264: bool,
    #[serde(default = "default_quality")]
    pub default_quality: String,
    #[serde(default)]
    pub cookies_file: String,
    #[serde(default)]
    pub use_edge_cookies: bool,
}

fn default_true() -> bool {
    true
}

fn default_quality() -> String {
    "best".to_string()
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            save_dir: String::new(),
            prefer_h264: true,
            default_quality: default_quality(),
            cookies_file: String::new(),
            use_edge_cookies: false,
        }
    }
}

#[derive(Serialize, Clone, Debug)]
pub struct AppMeta {
    pub version: String,
    pub data_dir: String,
    pub default_save_dir: String,
    pub bin_dir: String,
    pub ytdlp_version: String,
    pub ffmpeg_version: String,
    pub edge_path: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct JobEvent {
    pub job_id: String,
    pub status: String,
    pub percent: f64,
    pub downloaded: u64,
    pub total: u64,
    pub speed: f64,
    pub eta: Option<f64>,
    pub message: Option<String>,
    pub file: Option<String>,
    pub title: String,
    pub author: String,
    pub platform: String,
    pub platform_name: String,
    pub mode: String,
    pub quality: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct HistoryItem {
    pub id: String,
    pub title: String,
    pub author: String,
    pub platform: String,
    pub platform_name: String,
    pub mode: String,
    pub quality: String,
    pub file: String,
    pub size: u64,
    pub at: String,
    pub status: String,
    pub error: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
pub struct DownloadRequest {
    pub item: MediaItem,
    pub mode: String,
    #[serde(default)]
    pub format_id: Option<String>,
    #[serde(default)]
    pub quality_label: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct ProbeFile {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub has_video: bool,
    pub has_audio: bool,
    pub is_media: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct MergeResult {
    pub output: String,
    pub size: u64,
}
