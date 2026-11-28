use std::collections::HashMap;
use std::time::Duration;

use base64::Engine as _;

use crate::models::{AudioProbeResult, ProxyHttpRequest, ProxyHttpResponse};

pub async fn probe_audio_stream(
    client: &reqwest::Client,
    url: &str,
    headers: Option<&HashMap<String, String>>,
) -> AudioProbeResult {
    let trimmed = url.trim();
    if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
        return AudioProbeResult {
            ok: false,
            status_code: 0,
            content_type: String::new(),
            total_bytes: 0,
            error: Some("无效的音频链接协议".to_string()),
        };
    }

    let build_req = |with_range: bool| {
        let mut req = client.get(trimmed).timeout(Duration::from_secs(6));
        let mut has_ua = false;
        if let Some(hdrs) = headers {
            for (k, v) in hdrs {
                if k.eq_ignore_ascii_case("user-agent") {
                    has_ua = true;
                }
                req = req.header(k.as_str(), v.as_str());
            }
        }
        if !has_ua {
            req = req.header(
                "User-Agent",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36",
            );
        }
        if with_range {
            req = req.header("Range", "bytes=0-1023");
        }
        req
    };

    let mut resp = match build_req(true).send().await {
        Ok(r) => r,
        Err(e) => {
            return AudioProbeResult {
                ok: false,
                status_code: 0,
                content_type: String::new(),
                total_bytes: 0,
                error: Some(format!("连接失败: {e}")),
            };
        }
    };

    if resp.status().as_u16() == 416 {
        resp = match build_req(false).send().await {
            Ok(r) => r,
            Err(e) => {
                return AudioProbeResult {
                    ok: false,
                    status_code: 0,
                    content_type: String::new(),
                    total_bytes: 0,
                    error: Some(format!("连接失败: {e}")),
                };
            }
        };
    }

    let status_code = resp.status().as_u16();
    let content_type = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let ct_lower = content_type.to_ascii_lowercase();

    let total_bytes = resp
        .headers()
        .get(reqwest::header::CONTENT_RANGE)
        .and_then(|v| v.to_str().ok())
        .and_then(parse_total_bytes_from_content_range)
        .or_else(|| {
            if status_code == 200 {
                resp.headers()
                    .get(reqwest::header::CONTENT_LENGTH)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| s.trim().parse::<u64>().ok())
            } else {
                None
            }
        })
        .unwrap_or(0);

    if !resp.status().is_success() {
        return AudioProbeResult {
            ok: false,
            status_code,
            content_type,
            total_bytes,
            error: Some(format!("HTTP {status_code}")),
        };
    }

    let mut head = Vec::with_capacity(1024);
    while head.len() < 1024 {
        match resp.chunk().await {
            Ok(Some(chunk)) => {
                let need = 1024 - head.len();
                let take = chunk.len().min(need);
                head.extend_from_slice(&chunk[..take]);
            }
            Ok(None) => break,
            Err(e) => {
                if head.is_empty() {
                    return AudioProbeResult {
                        ok: false,
                        status_code,
                        content_type,
                        total_bytes,
                        error: Some(format!("读取音频头失败: {e}")),
                    };
                }
                break;
            }
        }
    }

    if head.is_empty() {
        return AudioProbeResult {
            ok: false,
            status_code,
            content_type,
            total_bytes,
            error: Some("上游返回空内容".to_string()),
        };
    }

    let is_magic_audio = looks_like_audio_bytes(&head);
    let is_text_or_html = ct_lower.starts_with("text/")
        || ct_lower.contains("html")
        || ct_lower.contains("json")
        || ct_lower.contains("xml")
        || looks_like_html_or_json(&head);

    if is_text_or_html && !is_magic_audio {
        let label = if content_type.is_empty() {
            "非音频文本/网页响应".to_string()
        } else {
            format!("非音频响应 ({content_type})")
        };
        return AudioProbeResult {
            ok: false,
            status_code,
            content_type,
            total_bytes,
            error: Some(label),
        };
    }

    let ct_is_audio = ct_lower.starts_with("audio/")
        || ct_lower.starts_with("video/")
        || ct_lower.contains("octet-stream")
        || ct_lower.contains("ogg")
        || ct_lower.contains("flac");

    if !is_magic_audio && !ct_is_audio {
        return AudioProbeResult {
            ok: false,
            status_code,
            content_type: content_type.clone(),
            total_bytes,
            error: Some(format!(
                "无法识别为音频流 ({})",
                if content_type.is_empty() {
                    "unknown"
                } else {
                    &content_type
                }
            )),
        };
    }

    AudioProbeResult {
        ok: true,
        status_code,
        content_type,
        total_bytes: if total_bytes > 0 {
            total_bytes
        } else {
            head.len() as u64
        },
        error: None,
    }
}

fn parse_total_bytes_from_content_range(header: &str) -> Option<u64> {
    let (_, total_part) = header.rsplit_once('/')?;
    let trimmed = total_part.trim();
    if trimmed == "*" {
        return None;
    }
    trimmed.parse::<u64>().ok()
}

pub fn looks_like_audio_bytes(buf: &[u8]) -> bool {
    if buf.len() < 4 {
        return false;
    }
    if &buf[0..3] == b"ID3" {
        return true;
    }
    if buf[0] == 0xff && (buf[1] & 0xe0) == 0xe0 && (buf[1] & 0x18) != 0x08 && (buf[1] & 0x06) != 0
    {
        return true;
    }
    if &buf[0..4] == b"fLaC" {
        return true;
    }
    if &buf[0..4] == b"OggS" {
        return true;
    }
    if &buf[0..4] == b"RIFF" {
        return true;
    }
    if &buf[0..4] == b"MAC " {
        return true;
    }
    if &buf[0..4] == b"ADIF" {
        return true;
    }
    if &buf[0..4] == b"\x1a\x45\xdf\xa3" {
        return true;
    }
    if buf.len() >= 8 && &buf[4..8] == b"ftyp" {
        return true;
    }
    false
}

fn looks_like_html_or_json(buf: &[u8]) -> bool {
    let Ok(s) = std::str::from_utf8(&buf[..buf.len().min(256)]) else {
        return false;
    };
    let t = s.trim_start().to_ascii_lowercase();
    t.starts_with("<!doctype")
        || t.starts_with("<html")
        || t.starts_with("<head")
        || t.starts_with("<script")
        || t.starts_with("<?xml")
        || t.starts_with("{\"")
        || t.starts_with("[{\"")
}

pub async fn execute_http_proxy(
    client: &reqwest::Client,
    req: ProxyHttpRequest,
) -> Result<ProxyHttpResponse, String> {
    let method_str = req
        .method
        .as_deref()
        .unwrap_or("GET")
        .trim()
        .to_ascii_uppercase();
    let method = reqwest::Method::from_bytes(method_str.as_bytes())
        .map_err(|e| format!("Invalid HTTP method '{method_str}': {e}"))?;

    let timeout = Duration::from_millis(req.timeout_ms.unwrap_or(15_000).clamp(1_000, 60_000));
    let mut builder = client.request(method, &req.url).timeout(timeout);

    let mut has_ua = false;
    if let Some(headers) = req.headers {
        for (k, v) in headers {
            if k.eq_ignore_ascii_case("user-agent") {
                has_ua = true;
            }
            builder = builder.header(k, v);
        }
    }
    if !has_ua {
        builder = builder.header(
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36",
        );
    }

    if let Some(body) = req.body {
        builder = builder.body(body);
    }

    let resp = builder
        .send()
        .await
        .map_err(|e| format!("HTTP proxy request failed: {e}"))?;

    let status_code = resp.status().as_u16();
    let mut resp_headers = HashMap::new();
    let mut set_cookies = Vec::new();
    for (k, v) in resp.headers() {
        if let Ok(val) = v.to_str() {
            let key_lower = k.as_str().to_ascii_lowercase();
            if key_lower == "set-cookie" {
                set_cookies.push(val.to_string());
            }
            resp_headers.insert(key_lower, val.to_string());
        }
    }

    let content_type = resp_headers
        .get("content-type")
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("Failed reading HTTP proxy response body: {e}"))?;

    let is_explicit_binary = content_type.starts_with("audio/")
        || content_type.starts_with("image/")
        || content_type.starts_with("video/")
        || content_type.contains("application/octet-stream");

    if !is_explicit_binary {
        if let Ok(text) = std::str::from_utf8(&bytes) {
            return Ok(ProxyHttpResponse {
                status_code,
                headers: resp_headers,
                set_cookies,
                body: text.to_string(),
                is_base64: false,
            });
        }
    }

    let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Ok(ProxyHttpResponse {
        status_code,
        headers: resp_headers,
        set_cookies,
        body: encoded,
        is_base64: true,
    })
}
