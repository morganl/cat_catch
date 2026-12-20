//! 抖音解析：沿用 douyin_dl_tool 的思路——无头 Edge 打开视频页，
//! 通过 CDP 捕获页面自己请求到的作品详情 JSON，取出真实播放地址。

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use base64::Engine;
use serde_json::{json, Value};

use crate::media::{MediaItem, BROWSER_UA};
use crate::paths::{hide, kill_tree};
use crate::ws::Ws;

const MOBILE_UA: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Mobile/15E148 Safari/604.1";

pub fn is_douyin(url: &str) -> bool {
    let l = url.to_lowercase();
    l.contains("douyin.com") || l.contains("iesdouyin.com")
}

fn find_aweme_id(url: &str) -> Option<String> {
    for marker in ["/video/", "/note/"] {
        if let Some(i) = url.find(marker) {
            let digits: String = url[i + marker.len()..]
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if digits.len() >= 6 {
                return Some(digits);
            }
        }
    }
    if let Some(i) = url.find("modal_id=") {
        let digits: String = url[i + "modal_id=".len()..]
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        if digits.len() >= 6 {
            return Some(digits);
        }
    }
    None
}

/// 解析作品 ID 与标准视频页地址（分享短链用移动端 UA 跟随重定向）
pub async fn resolve_id(client: &reqwest::Client, url: &str) -> Result<(String, String), String> {
    if let Some(id) = find_aweme_id(url) {
        return Ok((id.clone(), format!("https://www.douyin.com/video/{id}")));
    }
    let resp = client
        .get(url)
        .header(reqwest::header::USER_AGENT, MOBILE_UA)
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .map_err(|e| format!("打开分享链接失败：{e}"))?;
    let final_url = resp.url().to_string();
    drop(resp);
    let id = find_aweme_id(&final_url)
        .ok_or_else(|| format!("无法从链接解析作品 ID：{final_url}"))?;
    Ok((id.clone(), format!("https://www.douyin.com/video/{id}")))
}

fn url_list(v: &Value) -> Vec<String> {
    v.get("url_list")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

fn find_aweme<'a>(node: &'a Value, id: &str, depth: usize) -> Option<&'a Value> {
    if depth > 12 {
        return None;
    }
    if let Some(obj) = node.as_object() {
        let matches_id = match obj.get("aweme_id") {
            Some(Value::String(s)) => s == id,
            Some(Value::Number(n)) => n.to_string() == id,
            _ => false,
        };
        if matches_id {
            if let Some(video) = obj.get("video") {
                let has_play = video.get("play_addr").map(|v| !v.is_null()).unwrap_or(false);
                let has_dl = video
                    .get("download_addr")
                    .map(|v| !v.is_null())
                    .unwrap_or(false);
                if has_play || has_dl {
                    return Some(node);
                }
            }
        }
        for v in obj.values() {
            if let Some(r) = find_aweme(v, id, depth + 1) {
                return Some(r);
            }
        }
    } else if let Some(arr) = node.as_array() {
        for v in arr {
            if let Some(r) = find_aweme(v, id, depth + 1) {
                return Some(r);
            }
        }
    }
    None
}

fn build_item(aweme: &Value, id: &str, page_url: &str) -> MediaItem {
    let video = &aweme["video"];
    let desc = aweme
        .get("desc")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .or_else(|| aweme.get("preview_title").and_then(Value::as_str))
        .unwrap_or(id)
        .trim()
        .to_string();
    let author = aweme
        .pointer("/author/nickname")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let cover = [
        "/video/cover/url_list/0",
        "/video/origin_cover/url_list/0",
        "/video/dynamic_cover/url_list/0",
        "/author/avatar_thumb/url_list/0",
    ]
    .iter()
    .find_map(|p| aweme.pointer(p).and_then(Value::as_str))
    .unwrap_or("")
    .to_string();
    let duration = video
        .get("duration")
        .and_then(Value::as_f64)
        .map(|ms| ms / 1000.0);
    let mut direct_urls = url_list(&video["play_addr"]);
    for u in url_list(&video["download_addr"]) {
        if !direct_urls.contains(&u) {
            direct_urls.push(u);
        }
    }
    MediaItem {
        key: id.to_string(),
        platform: "douyin".to_string(),
        platform_name: "抖音".to_string(),
        title: desc,
        author,
        cover,
        duration,
        page_url: page_url.to_string(),
        formats: Vec::new(),
        direct_urls,
        filesize: None,
    }
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())
        .map(|a| a.port())
        .unwrap_or(9333)
}

fn cleanup_profile(profile: &Path) {
    for _ in 0..10 {
        if std::fs::remove_dir_all(profile).is_ok() || !profile.exists() {
            return;
        }
        std::thread::sleep(Duration::from_millis(300));
    }
}

fn http_get_json(port: u16, path: &str) -> Option<Value> {
    let addr = ("127.0.0.1", port).to_socket_addrs().ok()?.next()?;
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(1)).ok()?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(2)));
    write!(
        s,
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    )
    .ok()?;
    let mut raw = Vec::new();
    let mut tmp = [0u8; 4096];
    loop {
        match s.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => raw.extend_from_slice(&tmp[..n]),
            Err(_) => break,
        }
        if raw.len() > 1024 * 1024 {
            break;
        }
    }
    let text = String::from_utf8_lossy(&raw);
    let pos = text.find("\r\n\r\n")?;
    serde_json::from_str::<Value>(text[pos + 4..].trim()).ok()
}

fn wait_for_ws_url(port: u16, timeout: Duration) -> Result<String, String> {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if let Some(v) = http_get_json(port, "/json/version") {
            if let Some(u) = v.get("webSocketDebuggerUrl").and_then(Value::as_str) {
                return Ok(u.to_string());
            }
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    Err("等待无头 Edge 调试端口超时".to_string())
}

pub struct EdgeSession {
    child: Child,
    profile: PathBuf,
    ws: Ws,
    next_id: u64,
    events: Vec<Value>,
}

impl EdgeSession {
    pub fn launch(edge_bin: &Path) -> Result<Self, String> {
        let port = free_port();
        let profile =
            std::env::temp_dir().join(format!("cat-catch-edge-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&profile).map_err(|e| format!("无法创建临时浏览器配置：{e}"))?;
        let mut cmd = Command::new(edge_bin);
        cmd.arg("--headless=new")
            .arg(format!("--remote-debugging-port={port}"))
            .arg(format!("--user-data-dir={}", profile.display()))
            .args([
                "--no-first-run",
                "--no-default-browser-check",
                "--disable-gpu",
                "--disable-extensions",
                "--mute-audio",
                "about:blank",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        hide(&mut cmd);
        let child = cmd.spawn().map_err(|e| format!("启动无头 Edge 失败：{e}"))?;

        let ws_url = match wait_for_ws_url(port, Duration::from_secs(20)) {
            Ok(u) => u,
            Err(e) => {
                kill_tree(child.id());
                cleanup_profile(&profile);
                return Err(e);
            }
        };
        let path = ws_url
            .find("://")
            .and_then(|i| {
                ws_url[i + 3..]
                    .find('/')
                    .map(|j| ws_url[i + 3 + j..].to_string())
            })
            .unwrap_or_else(|| "/".to_string());
        let ws = match Ws::connect(port, &path) {
            Ok(w) => w,
            Err(e) => {
                kill_tree(child.id());
                cleanup_profile(&profile);
                return Err(e);
            }
        };
        Ok(Self {
            child,
            profile,
            ws,
            next_id: 0,
            events: Vec::new(),
        })
    }

    fn ingest(&mut self, text: String) {
        if let Ok(v) = serde_json::from_str::<Value>(&text) {
            if v.get("method").is_some() {
                self.events.push(v);
            }
        }
    }

    fn call(
        &mut self,
        method: &str,
        params: Value,
        session_id: Option<&str>,
        timeout: Duration,
    ) -> Result<Value, String> {
        self.next_id += 1;
        let id = self.next_id;
        let mut msg = json!({ "id": id, "method": method, "params": params });
        if let Some(sid) = session_id {
            msg["sessionId"] = Value::String(sid.to_string());
        }
        self.ws
            .send_text(&msg.to_string())
            .map_err(|e| format!("CDP 发送失败：{e}"))?;
        let deadline = Instant::now() + timeout;
        loop {
            let remain = deadline.saturating_duration_since(Instant::now());
            if remain.is_zero() {
                return Err(format!("CDP {method} 超时"));
            }
            match self.ws.poll_next(remain)? {
                None => return Err(format!("CDP {method} 超时")),
                Some(text) => {
                    let v: Value = match serde_json::from_str(&text) {
                        Ok(v) => v,
                        Err(_) => continue,
                    };
                    if v.get("id").and_then(Value::as_u64) == Some(id) {
                        if let Some(err) = v.get("error") {
                            return Err(format!("CDP {method} 失败：{err}"));
                        }
                        return Ok(v.get("result").cloned().unwrap_or(Value::Null));
                    }
                    if v.get("method").is_some() {
                        self.events.push(v);
                    }
                }
            }
        }
    }

    pub fn capture(
        &mut self,
        page_url: &str,
        aweme_id: &str,
        timeout: Duration,
    ) -> Result<MediaItem, String> {
        self.events.clear();
        let created = self.call(
            "Target.createTarget",
            json!({ "url": "about:blank" }),
            None,
            Duration::from_secs(15),
        )?;
        let target_id = created
            .get("targetId")
            .and_then(Value::as_str)
            .ok_or("CDP 未返回 targetId")?
            .to_string();
        let attached = self.call(
            "Target.attachToTarget",
            json!({ "targetId": target_id, "flatten": true }),
            None,
            Duration::from_secs(15),
        )?;
        let sid = attached
            .get("sessionId")
            .and_then(Value::as_str)
            .ok_or("CDP 未返回 sessionId")?
            .to_string();

        let _ = self.call("Network.enable", json!({}), Some(&sid), Duration::from_secs(15));
        let _ = self.call(
            "Emulation.setUserAgentOverride",
            json!({ "userAgent": BROWSER_UA, "platform": "Win32" }),
            Some(&sid),
            Duration::from_secs(15),
        );
        let _ = self.call(
            "Page.navigate",
            json!({ "url": page_url }),
            Some(&sid),
            Duration::from_secs(15),
        );

        let deadline = Instant::now() + timeout;
        let mut candidates: Vec<String> = Vec::new();
        let mut found: Option<MediaItem> = None;

        while Instant::now() < deadline && found.is_none() {
            let evs: Vec<Value> = self.events.drain(..).collect();
            for ev in evs {
                if ev.get("method").and_then(Value::as_str) != Some("Network.responseReceived") {
                    continue;
                }
                if ev.get("sessionId").and_then(Value::as_str) != Some(sid.as_str()) {
                    continue;
                }
                let url = ev
                    .pointer("/params/response/url")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_lowercase();
                if url.contains("aweme") || url.contains("iteminfo") || url.contains("detail") {
                    if let Some(rid) = ev.pointer("/params/requestId").and_then(Value::as_str) {
                        candidates.push(rid.to_string());
                    }
                }
            }

            for rid in candidates.drain(..) {
                let res = match self.call(
                    "Network.getResponseBody",
                    json!({ "requestId": rid }),
                    Some(&sid),
                    Duration::from_secs(10),
                ) {
                    Ok(r) => r,
                    Err(_) => continue,
                };
                let body = res.get("body").and_then(Value::as_str).unwrap_or("");
                if body.is_empty() {
                    continue;
                }
                let decoded = if res
                    .get("base64Encoded")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                {
                    base64::engine::general_purpose::STANDARD
                        .decode(body)
                        .ok()
                        .and_then(|b| String::from_utf8(b).ok())
                        .unwrap_or_default()
                } else {
                    body.to_string()
                };
                if !decoded.contains("play_addr") {
                    continue;
                }
                if let Ok(json) = serde_json::from_str::<Value>(&decoded) {
                    if let Some(aweme) = find_aweme(&json, aweme_id, 0) {
                        let item = build_item(aweme, aweme_id, page_url);
                        if !item.direct_urls.is_empty() {
                            found = Some(item);
                            break;
                        }
                    }
                }
            }

            if found.is_none() {
                if let Ok(Some(text)) = self.ws.poll_next(Duration::from_millis(300)) {
                    self.ingest(text);
                }
            }
        }

        let _ = self.call(
            "Target.closeTarget",
            json!({ "targetId": target_id }),
            None,
            Duration::from_secs(5),
        );

        found.ok_or_else(|| {
            format!("未捕获到作品 {aweme_id} 的播放地址（可能需要登录、私密或已失效）")
        })
    }

    pub fn close(self) {}
}

impl Drop for EdgeSession {
    fn drop(&mut self) {
        kill_tree(self.child.id());
        let _ = self.child.wait();
        cleanup_profile(&self.profile);
    }
}

/// 阻塞执行一批抖音作品捕获：复用同一个无头 Edge 实例，逐个打开视频页
pub fn capture_many(edge_bin: &Path, jobs: &[(String, String)]) -> Vec<Result<MediaItem, String>> {
    if jobs.is_empty() {
        return Vec::new();
    }
    let session = match EdgeSession::launch(edge_bin) {
        Ok(s) => s,
        Err(e) => return jobs.iter().map(|_| Err(e.clone())).collect(),
    };
    let mut session = session;
    let mut out = Vec::with_capacity(jobs.len());
    for (id, page) in jobs {
        out.push(session.capture(page, id, Duration::from_secs(30)));
    }
    session.close();
    out
}
