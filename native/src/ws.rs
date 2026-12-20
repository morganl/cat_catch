use std::io::{ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

use base64::Engine;

pub struct Ws {
    stream: TcpStream,
    buf: Vec<u8>,
    frag: Vec<u8>,
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

impl Ws {
    pub fn connect(port: u16, path: &str) -> Result<Self, String> {
        let addr = ("127.0.0.1", port)
            .to_socket_addrs()
            .map_err(|e| format!("无法解析本地调试端口：{e}"))?
            .next()
            .ok_or_else(|| "无法解析本地调试端口".to_string())?;
        let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(5))
            .map_err(|e| format!("连接调试端口失败：{e}"))?;
        let _ = stream.set_nodelay(true);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
        let key = base64::engine::general_purpose::STANDARD.encode(uuid::Uuid::new_v4().as_bytes());
        let req = format!(
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n"
        );
        stream
            .write_all(req.as_bytes())
            .map_err(|e| format!("WebSocket 握手失败：{e}"))?;
        let mut raw: Vec<u8> = Vec::new();
        let mut tmp = [0u8; 2048];
        loop {
            if let Some(pos) = find(&raw, b"\r\n\r\n") {
                let head = String::from_utf8_lossy(&raw[..pos]);
                let first = head.lines().next().unwrap_or("");
                if !first.contains(" 101") {
                    return Err(format!("WebSocket 握手被拒绝：{first}"));
                }
                let rest = raw[pos + 4..].to_vec();
                return Ok(Self {
                    stream,
                    buf: rest,
                    frag: Vec::new(),
                });
            }
            let n = stream
                .read(&mut tmp)
                .map_err(|e| format!("WebSocket 握手读取失败：{e}"))?;
            if n == 0 {
                return Err("WebSocket 握手连接已关闭".into());
            }
            raw.extend_from_slice(&tmp[..n]);
            if raw.len() > 64 * 1024 {
                return Err("WebSocket 握手响应过长".into());
            }
        }
    }

    fn send_frame(&mut self, opcode: u8, payload: &[u8]) -> Result<(), String> {
        let mut frame = Vec::with_capacity(payload.len() + 14);
        frame.push(0x80 | opcode);
        let len = payload.len();
        if len < 126 {
            frame.push(0x80 | len as u8);
        } else if len <= 0xFFFF {
            frame.push(0x80 | 126);
            frame.extend_from_slice(&(len as u16).to_be_bytes());
        } else {
            frame.push(0x80 | 127);
            frame.extend_from_slice(&(len as u64).to_be_bytes());
        }
        let mask = [0x5Au8, 0x3C, 0x91, 0xE7];
        frame.extend_from_slice(&mask);
        frame.extend(payload.iter().enumerate().map(|(i, b)| b ^ mask[i % 4]));
        self.stream
            .write_all(&frame)
            .map_err(|e| format!("WebSocket 发送失败：{e}"))?;
        let _ = self.stream.flush();
        Ok(())
    }

    pub fn send_text(&mut self, text: &str) -> Result<(), String> {
        self.send_frame(0x1, text.as_bytes())
    }

    fn try_parse(&mut self) -> Option<(bool, u8, Vec<u8>)> {
        let buf = &self.buf;
        if buf.len() < 2 {
            return None;
        }
        let fin = buf[0] & 0x80 != 0;
        let opcode = buf[0] & 0x0F;
        let masked = buf[1] & 0x80 != 0;
        let len7 = (buf[1] & 0x7F) as usize;
        let mut off = 2usize;
        let len: u64 = if len7 < 126 {
            len7 as u64
        } else if len7 == 126 {
            if buf.len() < 4 {
                return None;
            }
            off = 4;
            u16::from_be_bytes([buf[2], buf[3]]) as u64
        } else {
            if buf.len() < 10 {
                return None;
            }
            off = 10;
            u64::from_be_bytes([
                buf[2], buf[3], buf[4], buf[5], buf[6], buf[7], buf[8], buf[9],
            ])
        };
        let mask = if masked {
            if buf.len() < off + 4 {
                return None;
            }
            let m = [buf[off], buf[off + 1], buf[off + 2], buf[off + 3]];
            off += 4;
            Some(m)
        } else {
            None
        };
        let total = off.checked_add(usize::try_from(len).ok()?)?;
        if buf.len() < total {
            return None;
        }
        let mut payload = buf[off..total].to_vec();
        if let Some(m) = mask {
            for (i, b) in payload.iter_mut().enumerate() {
                *b ^= m[i % 4];
            }
        }
        self.buf.drain(..total);
        Some((fin, opcode, payload))
    }

    /// 读取下一条完整文本消息；超时返回 Ok(None)
    pub fn poll_next(&mut self, timeout: Duration) -> Result<Option<String>, String> {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some((fin, opcode, payload)) = self.try_parse() {
                match opcode {
                    0x1 | 0x0 => {
                        self.frag.extend_from_slice(&payload);
                        if fin {
                            let msg = std::mem::take(&mut self.frag);
                            return Ok(Some(String::from_utf8_lossy(&msg).into_owned()));
                        }
                    }
                    0x9 => {
                        self.send_frame(0xA, &payload)?;
                    }
                    0xA => {}
                    0x8 => return Err("WebSocket 已关闭".into()),
                    _ => {}
                }
                continue;
            }
            let now = Instant::now();
            if now >= deadline {
                return Ok(None);
            }
            let wait = (deadline - now).min(Duration::from_millis(200));
            let _ = self.stream.set_read_timeout(Some(wait));
            let mut tmp = [0u8; 16384];
            match self.stream.read(&mut tmp) {
                Ok(0) => return Err("WebSocket 连接已关闭".into()),
                Ok(n) => self.buf.extend_from_slice(&tmp[..n]),
                Err(e) if e.kind() == ErrorKind::WouldBlock || e.kind() == ErrorKind::TimedOut => {}
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => return Err(format!("WebSocket 读取失败：{e}")),
            }
        }
    }
}
