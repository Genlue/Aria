use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use futures_util::StreamExt;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncSeekExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::RwLock;

#[derive(Debug, Clone)]
struct ProxyEntry {
    url: String,
    headers: HashMap<String, String>,
}

#[derive(Clone)]
pub struct AudioProxy {
    port: u16,
    entries: Arc<RwLock<HashMap<String, ProxyEntry>>>,
    client: reqwest::Client,
}

impl AudioProxy {
    pub async fn start() -> Result<Self, String> {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|e| format!("Failed to bind audio proxy: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("Failed to read audio proxy port: {e}"))?
            .port();

        let client = crate::http_utils::build_direct_client(Duration::from_secs(5), None)
            .map_err(|e| format!("Failed to create proxy HTTP client: {e}"))?;

        let proxy = Self {
            port,
            entries: Arc::new(RwLock::new(HashMap::new())),
            client,
        };

        let bg = proxy.clone();
        tokio::spawn(async move {
            loop {
                match listener.accept().await {
                    Ok((stream, _addr)) => {
                        let handler = bg.clone();
                        tokio::spawn(async move {
                            let _ = handler.handle_connection(stream).await;
                        });
                    }
                    Err(_) => {
                        tokio::time::sleep(Duration::from_millis(50)).await;
                    }
                }
            }
        });

        Ok(proxy)
    }

    pub async fn register(&self, url: String, headers: HashMap<String, String>) -> String {
        let token = uuid::Uuid::new_v4().simple().to_string();
        let mut guard = self.entries.write().await;
        if guard.len() > 256 {
            // Keep registry bounded without evicting recent entries arbitrarily; remove 64 entries
            let keys: Vec<String> = guard.keys().take(64).cloned().collect();
            for k in keys {
                guard.remove(&k);
            }
        }
        guard.insert(token.clone(), ProxyEntry { url, headers });
        format!("http://127.0.0.1:{}/stream/{}", self.port, token)
    }

    async fn handle_connection(&self, stream: TcpStream) -> Result<(), String> {
        let (reader_half, mut writer) = stream.into_split();
        let mut reader = BufReader::new(reader_half);

        let mut request_line = String::new();
        let n = reader
            .read_line(&mut request_line)
            .await
            .map_err(|e| e.to_string())?;
        if n == 0 {
            return Ok(());
        }

        let mut parts = request_line.split_whitespace();
        let method = parts.next().unwrap_or("").to_uppercase();
        let path = parts.next().unwrap_or("");

        let mut req_headers = HashMap::new();
        loop {
            let mut line = String::new();
            let read = reader.read_line(&mut line).await.map_err(|e| e.to_string())?;
            if read == 0 || line == "\r\n" || line == "\n" {
                break;
            }
            if let Some((k, v)) = line.split_once(':') {
                req_headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
            }
        }

        if method == "OPTIONS" {
            let resp = "HTTP/1.1 204 No Content\r\n\
                Access-Control-Allow-Origin: *\r\n\
                Access-Control-Allow-Methods: GET, HEAD, OPTIONS\r\n\
                Access-Control-Allow-Headers: Range, Content-Type, Accept, Origin\r\n\
                Access-Control-Expose-Headers: Content-Length, Content-Range, Accept-Ranges, Content-Type\r\n\
                Access-Control-Max-Age: 86400\r\n\
                Connection: close\r\n\r\n";
            writer.write_all(resp.as_bytes()).await.map_err(|e| e.to_string())?;
            return Ok(());
        }

        if method != "GET" && method != "HEAD" {
            return write_simple_error(&mut writer, 405, "Method Not Allowed").await;
        }

        let clean_path = path.split('?').next().unwrap_or(path);
        let token = match clean_path.strip_prefix("/stream/") {
            Some(t) if !t.is_empty() => t,
            _ => return write_simple_error(&mut writer, 404, "Not Found").await,
        };

        let entry = {
            let guard = self.entries.read().await;
            guard.get(token).cloned()
        };
        let Some(entry) = entry else {
            return write_simple_error(&mut writer, 404, "Stream Token Not Found").await;
        };

        let range_header = req_headers.get("range").cloned();
        let is_head = method == "HEAD";

        if let Some(local_path) = resolve_local_path(&entry.url) {
            return serve_local_file(&mut writer, &local_path, range_header.as_deref(), is_head)
                .await;
        }

        self.serve_remote(&mut writer, &entry, range_header.as_deref(), is_head)
            .await
    }

    async fn serve_remote<W: AsyncWriteExt + Unpin>(
        &self,
        writer: &mut W,
        entry: &ProxyEntry,
        range_header: Option<&str>,
        is_head: bool,
    ) -> Result<(), String> {
        let build_req = |c: &reqwest::Client| {
            let mut req = if is_head {
                c.get(&entry.url)
            } else {
                c.get(&entry.url)
            };

            let mut has_ua = false;
            for (k, v) in &entry.headers {
                if k.eq_ignore_ascii_case("user-agent") {
                    has_ua = true;
                }
                req = req.header(k.as_str(), v.as_str());
            }
            if !has_ua {
                req = req.header(
                    "User-Agent",
                    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36",
                );
            }
            if let Some(range) = range_header {
                req = req.header("Range", range);
            }
            req
        };

        let clients = [
            &self.client,
            crate::http_utils::fallback_fresh_http1_client(),
            crate::http_utils::fallback_system_proxy_client(),
        ];
        let mut resp_opt = None;
        let mut last_err = String::new();
        for c in clients {
            match build_req(c).send().await {
                Ok(r) => {
                    resp_opt = Some(r);
                    break;
                }
                Err(e) => {
                    last_err = e.to_string();
                }
            }
        }
        let resp = match resp_opt {
            Some(r) => r,
            None => {
                return write_simple_error(writer, 502, &format!("Upstream error: {last_err}")).await;
            }
        };

        let status = resp.status();
        let status_code = status.as_u16();
        let reason = status.canonical_reason().unwrap_or("OK");

        let resp_headers = resp.headers();
        let content_type = resp_headers
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .filter(|ct| !ct.is_empty() && *ct != "application/octet-stream")
            .map(|s| s.to_string())
            .unwrap_or_else(|| guess_mime_from_url(&entry.url));

        let content_length = resp_headers
            .get(reqwest::header::CONTENT_LENGTH)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());
        let content_range = resp_headers
            .get(reqwest::header::CONTENT_RANGE)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());
        let accept_ranges = resp_headers
            .get(reqwest::header::ACCEPT_RANGES)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("bytes");

        let mut header_buf = format!(
            "HTTP/1.1 {status_code} {reason}\r\n\
             Content-Type: {content_type}\r\n\
             Accept-Ranges: {accept_ranges}\r\n\
             Access-Control-Allow-Origin: *\r\n\
             Access-Control-Expose-Headers: Content-Length, Content-Range, Accept-Ranges, Content-Type\r\n\
             Cache-Control: no-cache\r\n\
             Connection: close\r\n"
        );
        if let Some(cl) = content_length {
            header_buf.push_str(&format!("Content-Length: {cl}\r\n"));
        }
        if let Some(cr) = content_range {
            header_buf.push_str(&format!("Content-Range: {cr}\r\n"));
        }
        header_buf.push_str("\r\n");

        writer
            .write_all(header_buf.as_bytes())
            .await
            .map_err(|e| e.to_string())?;

        if is_head {
            writer.flush().await.map_err(|e| e.to_string())?;
            return Ok(());
        }

        let mut stream = resp.bytes_stream();
        while let Some(chunk) = stream.next().await {
            match chunk {
                Ok(bytes) => {
                    if writer.write_all(&bytes).await.is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        let _ = writer.flush().await;
        Ok(())
    }
}

async fn serve_local_file<W: AsyncWriteExt + Unpin>(
    writer: &mut W,
    path: &Path,
    range_header: Option<&str>,
    is_head: bool,
) -> Result<(), String> {
    let mut file = match tokio::fs::File::open(path).await {
        Ok(f) => f,
        Err(_) => return write_simple_error(writer, 404, "Local File Not Found").await,
    };
    let meta = file.metadata().await.map_err(|e| e.to_string())?;
    let total_len = meta.len();
    let content_type = guess_mime_from_path(path);

    if total_len == 0 {
        let header = format!(
            "HTTP/1.1 200 OK\r\n\
             Content-Type: {content_type}\r\n\
             Content-Length: 0\r\n\
             Accept-Ranges: bytes\r\n\
             Access-Control-Allow-Origin: *\r\n\
             Access-Control-Expose-Headers: Content-Length, Content-Range, Accept-Ranges, Content-Type\r\n\
             Connection: close\r\n\r\n"
        );
        writer
            .write_all(header.as_bytes())
            .await
            .map_err(|e| e.to_string())?;
        return Ok(());
    }

    let (status_line, start, send_len, content_range_hdr) = if let Some(range) = range_header
    {
        if let Some((s, e)) = parse_byte_range(range, total_len) {
            let len = e - s + 1;
            (
                "HTTP/1.1 206 Partial Content",
                s,
                len,
                Some(format!("bytes {s}-{e}/{total_len}")),
            )
        } else {
            let header = format!(
                "HTTP/1.1 416 Range Not Satisfiable\r\n\
                 Content-Range: bytes */{total_len}\r\n\
                 Access-Control-Allow-Origin: *\r\n\
                 Connection: close\r\n\r\n"
            );
            writer
                .write_all(header.as_bytes())
                .await
                .map_err(|e| e.to_string())?;
            return Ok(());
        }
    } else {
        ("HTTP/1.1 200 OK", 0, total_len, None)
    };

    let mut header = format!(
        "{status_line}\r\n\
         Content-Type: {content_type}\r\n\
         Content-Length: {send_len}\r\n\
         Accept-Ranges: bytes\r\n\
         Access-Control-Allow-Origin: *\r\n\
         Access-Control-Expose-Headers: Content-Length, Content-Range, Accept-Ranges, Content-Type\r\n\
         Connection: close\r\n"
    );
    if let Some(cr) = content_range_hdr {
        header.push_str(&format!("Content-Range: {cr}\r\n"));
    }
    header.push_str("\r\n");

    writer
        .write_all(header.as_bytes())
        .await
        .map_err(|e| e.to_string())?;

    if is_head {
        writer.flush().await.map_err(|e| e.to_string())?;
        return Ok(());
    }

    file.seek(std::io::SeekFrom::Start(start))
        .await
        .map_err(|e| e.to_string())?;

    let mut remaining = send_len;
    let mut buf = vec![0u8; 64 * 1024];
    while remaining > 0 {
        let to_read = (remaining as usize).min(buf.len());
        let read = file
            .read(&mut buf[..to_read])
            .await
            .map_err(|e| e.to_string())?;
        if read == 0 {
            break;
        }
        if writer.write_all(&buf[..read]).await.is_err() {
            break;
        }
        remaining -= read as u64;
    }
    let _ = writer.flush().await;
    Ok(())
}

fn parse_byte_range(header: &str, total_len: u64) -> Option<(u64, u64)> {
    let spec = header.trim().strip_prefix("bytes=")?;
    let first_range = spec.split(',').next()?.trim();
    let (start_str, end_str) = first_range.split_once('-')?;

    if start_str.is_empty() {
        let suffix: u64 = end_str.parse().ok()?;
        if suffix == 0 || total_len == 0 {
            return None;
        }
        let start = total_len.saturating_sub(suffix);
        return Some((start, total_len - 1));
    }

    let start: u64 = start_str.parse().ok()?;
    if start >= total_len {
        return None;
    }
    let end = if end_str.is_empty() {
        total_len - 1
    } else {
        let parsed: u64 = end_str.parse().ok()?;
        if parsed < start {
            return None;
        }
        parsed.min(total_len - 1)
    };
    Some((start, end))
}

fn resolve_local_path(url: &str) -> Option<PathBuf> {
    if let Some(rest) = url.strip_prefix("file:///") {
        let decoded = urlencoding::decode(rest).unwrap_or_else(|_| rest.into());
        #[cfg(windows)]
        let normalized = decoded.replace('/', "\\");
        #[cfg(not(windows))]
        let normalized = format!("/{decoded}");
        return Some(PathBuf::from(normalized));
    }
    if let Some(rest) = url.strip_prefix("file://") {
        let decoded = urlencoding::decode(rest).unwrap_or_else(|_| rest.into());
        return Some(PathBuf::from(decoded.into_owned()));
    }
    if !url.starts_with("http://") && !url.starts_with("https://") {
        let p = Path::new(url);
        if p.exists() {
            return Some(p.to_path_buf());
        }
    }
    None
}

fn guess_mime_from_url(url: &str) -> String {
    let clean = url.split('?').next().unwrap_or(url);
    guess_mime_from_path(Path::new(clean))
}

fn guess_mime_from_path(path: &Path) -> String {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("mp3") => "audio/mpeg".to_string(),
        Some("flac") => "audio/flac".to_string(),
        Some("wav") => "audio/wav".to_string(),
        Some("m4a") | Some("mp4") => "audio/mp4".to_string(),
        Some("ogg") => "audio/ogg".to_string(),
        Some("opus") => "audio/opus".to_string(),
        Some("aac") => "audio/aac".to_string(),
        Some("webm") => "audio/webm".to_string(),
        _ => "audio/mpeg".to_string(),
    }
}

async fn write_simple_error<W: AsyncWriteExt + Unpin>(
    writer: &mut W,
    status: u16,
    msg: &str,
) -> Result<(), String> {
    let resp = format!(
        "HTTP/1.1 {status} {msg}\r\n\
         Content-Type: text/plain; charset=utf-8\r\n\
         Content-Length: {}\r\n\
         Access-Control-Allow-Origin: *\r\n\
         Connection: close\r\n\r\n{msg}",
        msg.len()
    );
    writer
        .write_all(resp.as_bytes())
        .await
        .map_err(|e| e.to_string())
}
