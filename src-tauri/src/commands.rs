use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

use base64::Engine as _;
use tauri::State;

use crate::audio_proxy::AudioProxy;
use crate::cache::{make_track_key, CacheManager};
use crate::local_music;
use crate::models::{
    AppSettings, AudioProbeResult, CacheStats, CachedAudioEntry, ChartInfo, DownloadRecord,
    LibraryState, LxSourceMeta, LyricData, PlaylistDetail, PlaylistSummary, ProxyHttpRequest,
    ProxyHttpResponse, SearchResult, StreamInfo, Track, UpdateInfo, UserPlaylist,
};
use crate::sources::MusicEngine;
use crate::storage::Storage;
use crate::updater;

pub struct AppState {
    pub storage: Storage,
    pub cache: CacheManager,
    pub audio_proxy: AudioProxy,
    pub music_engine: MusicEngine,
    pub http_client: reqwest::Client,
}

#[tauri::command]
pub fn window_minimize(window: tauri::WebviewWindow) -> Result<(), String> {
    window.minimize().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn window_toggle_maximize(window: tauri::WebviewWindow) -> Result<bool, String> {
    let is_max = window.is_maximized().map_err(|e| e.to_string())?;
    if is_max {
        window.unmaximize().map_err(|e| e.to_string())?;
        Ok(false)
    } else {
        window.maximize().map_err(|e| e.to_string())?;
        Ok(true)
    }
}

#[tauri::command]
pub fn window_close(window: tauri::WebviewWindow) -> Result<(), String> {
    window.close().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn window_start_dragging(window: tauri::WebviewWindow) -> Result<(), String> {
    window.start_dragging().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn music_search(
    state: State<'_, AppState>,
    source: String,
    keyword: String,
    page: Option<u32>,
    limit: Option<u32>,
) -> Result<SearchResult, String> {
    let page = page.unwrap_or(1).max(1);
    let limit = limit.unwrap_or(30).clamp(1, 100);
    let cache_key = format!("{}|{}|{}|{}", source.trim().to_ascii_lowercase(), keyword.trim().to_ascii_lowercase(), page, limit);
    if let Some(hit) = state.cache.get_cached_search(&cache_key) {
        return Ok(hit);
    }
    let res = state
        .music_engine
        .search(&source, &keyword, page, limit)
        .await?;
    if !res.tracks.is_empty() {
        state.cache.put_cached_search(cache_key, res.clone());
    }
    Ok(res)
}

#[tauri::command]
pub async fn music_get_charts(
    state: State<'_, AppState>,
    source: String,
) -> Result<Vec<ChartInfo>, String> {
    let key = source.trim().to_ascii_lowercase();
    if let Some(hit) = state.cache.get_cached_charts(&key) {
        return Ok(hit);
    }
    let res = state.music_engine.get_charts(&source).await?;
    if !res.is_empty() {
        state.cache.put_cached_charts(&key, res.clone());
    }
    Ok(res)
}

#[tauri::command]
pub async fn music_get_chart_tracks(
    state: State<'_, AppState>,
    source: String,
    chart_id: String,
    page: Option<u32>,
    limit: Option<u32>,
) -> Result<SearchResult, String> {
    let page = page.unwrap_or(1).max(1);
    let limit = limit.unwrap_or(50).clamp(1, 100);
    let key = format!("{}|{}|{}|{}", source.trim().to_ascii_lowercase(), chart_id, page, limit);
    if let Some(hit) = state.cache.get_cached_chart_tracks(&key) {
        return Ok(hit);
    }
    let res = state
        .music_engine
        .get_chart_tracks(&source, &chart_id, page, limit)
        .await?;
    if !res.tracks.is_empty() {
        state.cache.put_cached_chart_tracks(key, res.clone());
    }
    Ok(res)
}

#[tauri::command]
pub async fn music_get_hot_playlists(
    state: State<'_, AppState>,
    source: String,
    page: Option<u32>,
    limit: Option<u32>,
) -> Result<Vec<PlaylistSummary>, String> {
    let page = page.unwrap_or(1).max(1);
    let limit = limit.unwrap_or(20).clamp(1, 60);
    let key = format!("{}|{}|{}", source.trim().to_ascii_lowercase(), page, limit);
    if let Some(hit) = state.cache.get_cached_hot_playlists(&key) {
        return Ok(hit);
    }
    let res = state
        .music_engine
        .get_hot_playlists(&source, page, limit)
        .await?;
    if !res.is_empty() {
        state.cache.put_cached_hot_playlists(key, res.clone());
    }
    Ok(res)
}

#[tauri::command]
pub async fn music_get_playlist_tracks(
    state: State<'_, AppState>,
    source: String,
    playlist_id: String,
) -> Result<PlaylistDetail, String> {
    let key = format!("{}|{}", source.trim().to_ascii_lowercase(), playlist_id);
    if let Some(hit) = state.cache.get_cached_playlist_tracks(&key) {
        return Ok(hit);
    }
    let res = state
        .music_engine
        .get_playlist_tracks(&source, &playlist_id)
        .await?;
    if !res.tracks.is_empty() {
        state.cache.put_cached_playlist_tracks(key, res.clone());
    }
    Ok(res)
}

#[tauri::command]
pub async fn music_find_fallback_candidates(
    state: State<'_, AppState>,
    track: Track,
) -> Result<Vec<Track>, String> {
    Ok(state.music_engine.find_fallback_candidates(&track).await)
}

#[tauri::command]
pub async fn music_get_url(
    state: State<'_, AppState>,
    track: Track,
    quality: Option<String>,
) -> Result<StreamInfo, String> {
    let settings = state.storage.get_settings();
    let q = quality.unwrap_or_else(|| settings.quality.clone());

    state
        .cache
        .set_protected_track(Some(make_track_key(&track)));

    // 1. Serve directly from disk cache when available (zero re-parsing)
    if let Some((path, entry)) = state.cache.lookup_audio(&track, &q) {
        let local_path = path.to_string_lossy().to_string();
        let proxy_url = state
            .audio_proxy
            .register(local_path.clone(), HashMap::new())
            .await;
        return Ok(StreamInfo {
            url: local_path,
            proxy_url,
            quality: entry.actual_quality,
            source: entry.actual_source,
            headers: HashMap::new(),
            cached: true,
        });
    }

    // 2. Resolve online stream and trigger automatic background caching
    let info = state
        .music_engine
        .get_url(&track, &q, &state.audio_proxy)
        .await?;

    if settings.cache_enabled {
        state.cache.schedule_audio_cache(
            track,
            q,
            info.quality.clone(),
            info.source.clone(),
            info.url.clone(),
            info.headers.clone(),
            settings.cache_max_mb,
        );
    }

    Ok(info)
}

#[tauri::command]
pub async fn music_get_lyric(
    state: State<'_, AppState>,
    track: Track,
) -> Result<LyricData, String> {
    if let Some(cached) = state.cache.lookup_lyric(&track) {
        return Ok(cached);
    }
    let lyric = state.music_engine.get_lyric(&track).await?;
    let settings = state.storage.get_settings();
    if settings.cache_enabled && !lyric.lyric.trim().is_empty() {
        let _ = state.cache.save_lyric(&track, &lyric);
    }
    Ok(lyric)
}

#[tauri::command]
pub async fn audio_proxy_register(
    state: State<'_, AppState>,
    url: String,
    headers: Option<HashMap<String, String>>,
    track: Option<Track>,
    quality: Option<String>,
    actual_source: Option<String>,
) -> Result<String, String> {
    let hdrs = headers.unwrap_or_default();
    let proxy_url = state
        .audio_proxy
        .register(url.clone(), hdrs.clone())
        .await;

    if let Some(t) = track {
        let settings = state.storage.get_settings();
        state.cache.set_protected_track(Some(make_track_key(&t)));
        if settings.cache_enabled {
            let q = quality.unwrap_or_else(|| settings.quality.clone());
            let src = actual_source.unwrap_or_else(|| t.source.clone());
            state.cache.schedule_audio_cache(
                t,
                q.clone(),
                q,
                src,
                url,
                hdrs,
                settings.cache_max_mb,
            );
        }
    }

    Ok(proxy_url)
}

#[tauri::command]
pub async fn audio_probe_url(
    state: State<'_, AppState>,
    url: String,
    headers: Option<HashMap<String, String>>,
) -> Result<AudioProbeResult, String> {
    Ok(probe_audio_stream(&state.http_client, &url, headers.as_ref()).await)
}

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

    // Some servers reject Range requests with 416; retry once without Range and read only 1KB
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

    // Read only the first up to 1024 bytes so we never pull an entire track during probing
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
    // ID3 tag (MP3/FLAC/AAC)
    if &buf[0..3] == b"ID3" {
        return true;
    }
    // MP3 / ADTS frame sync (11 set bits: 0xFF 0xE0..0xFF, excluding 0xFF 0xFF 0xFF)
    if buf[0] == 0xff && (buf[1] & 0xe0) == 0xe0 && (buf[1] & 0x18) != 0x08 && (buf[1] & 0x06) != 0
    {
        return true;
    }
    // FLAC
    if &buf[0..4] == b"fLaC" {
        return true;
    }
    // Ogg / Opus / Vorbis
    if &buf[0..4] == b"OggS" {
        return true;
    }
    // WAV / RIFF
    if &buf[0..4] == b"RIFF" {
        return true;
    }
    // APE
    if &buf[0..4] == b"MAC " {
        return true;
    }
    // ADIF AAC
    if &buf[0..4] == b"ADIF" {
        return true;
    }
    // WebM / Matroska EBML
    if &buf[0..4] == b"\x1a\x45\xdf\xa3" {
        return true;
    }
    // MP4 / M4A (ISO BMFF: size + "ftyp")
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

#[tauri::command]
pub async fn http_proxy_request(
    state: State<'_, AppState>,
    req: ProxyHttpRequest,
) -> Result<ProxyHttpResponse, String> {
    execute_http_proxy(&state.http_client, req).await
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

#[tauri::command]
pub fn lx_sources_list(state: State<'_, AppState>) -> Result<Vec<LxSourceMeta>, String> {
    Ok(state.storage.list_lx_sources())
}

#[tauri::command]
pub fn lx_source_import_text(
    state: State<'_, AppState>,
    script_text: String,
    origin_url: Option<String>,
) -> Result<LxSourceMeta, String> {
    state.storage.import_lx_source(&script_text, origin_url)
}

#[tauri::command]
pub async fn lx_source_import_url(
    state: State<'_, AppState>,
    url: String,
) -> Result<LxSourceMeta, String> {
    let resp = state
        .http_client
        .get(&url)
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64)")
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .map_err(|e| format!("Failed to fetch LX script URL: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("LX script URL returned HTTP {}", resp.status()));
    }
    let script_text = resp
        .text()
        .await
        .map_err(|e| format!("Failed to read LX script text: {e}"))?;
    state.storage.import_lx_source(&script_text, Some(url))
}

#[tauri::command]
pub fn lx_source_remove(state: State<'_, AppState>, id: String) -> Result<bool, String> {
    state.storage.remove_lx_source(&id)
}

#[tauri::command]
pub fn lx_source_set_active(
    state: State<'_, AppState>,
    id: Option<String>,
) -> Result<Option<String>, String> {
    state.storage.set_active_lx_source(id)
}

#[tauri::command]
pub fn lx_source_get_script(state: State<'_, AppState>, id: String) -> Result<String, String> {
    state.storage.get_lx_source_script(&id)
}

#[tauri::command]
pub fn library_load(state: State<'_, AppState>) -> Result<LibraryState, String> {
    Ok(state.storage.get_library())
}

#[tauri::command]
pub fn library_toggle_favorite(state: State<'_, AppState>, track: Track) -> Result<bool, String> {
    state.storage.toggle_favorite(track)
}

#[tauri::command]
pub fn library_create_playlist(
    state: State<'_, AppState>,
    name: String,
) -> Result<UserPlaylist, String> {
    state.storage.create_playlist(name)
}

#[tauri::command]
pub fn library_delete_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
) -> Result<bool, String> {
    state.storage.delete_playlist(&playlist_id)
}

#[tauri::command]
pub fn library_add_to_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
    track: Track,
) -> Result<UserPlaylist, String> {
    state.storage.add_to_playlist(&playlist_id, track)
}

#[tauri::command]
pub fn library_remove_from_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
    track_id: String,
    source: Option<String>,
) -> Result<UserPlaylist, String> {
    state
        .storage
        .remove_from_playlist(&playlist_id, &track_id, source.as_deref().unwrap_or(""))
}

#[tauri::command]
pub fn library_record_history(state: State<'_, AppState>, track: Track) -> Result<(), String> {
    state.storage.record_history(track)
}

#[tauri::command]
pub fn library_clear_history(state: State<'_, AppState>) -> Result<(), String> {
    state.storage.clear_history()
}

#[tauri::command]
pub fn settings_save(
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<AppSettings, String> {
    let saved = state.storage.save_settings(settings)?;
    if saved.cache_max_mb > 0 {
        state
            .cache
            .evict_to_limit(saved.cache_max_mb.saturating_mul(1024 * 1024));
    }
    Ok(saved)
}

#[tauri::command]
pub async fn local_scan_folder(
    state: State<'_, AppState>,
    folder: String,
) -> Result<Vec<Track>, String> {
    let folder_clone = folder.clone();
    let tracks = tokio::task::spawn_blocking(move || local_music::scan_folder(Path::new(&folder_clone)))
        .await
        .map_err(|e| format!("Scan task failed: {e}"))??;
    state.storage.add_local_folder(&folder)?;
    Ok(tracks)
}

#[tauri::command]
pub fn local_remove_folder(
    state: State<'_, AppState>,
    folder: String,
) -> Result<AppSettings, String> {
    state.storage.remove_local_folder(&folder)
}

#[tauri::command]
pub async fn local_list_tracks(state: State<'_, AppState>) -> Result<Vec<Track>, String> {
    let folders = state.storage.get_settings().local_folders;
    tokio::task::spawn_blocking(move || local_music::list_all_local_tracks(&folders))
        .await
        .map_err(|e| format!("List local tracks task failed: {e}"))
}

#[tauri::command]
pub async fn track_download(
    state: State<'_, AppState>,
    track: Track,
    quality: Option<String>,
    stream_url: Option<String>,
    headers: Option<HashMap<String, String>>,
) -> Result<DownloadRecord, String> {
    let q = quality.unwrap_or_else(|| state.storage.get_settings().quality);

    // Fast path: if already cached on disk at >= requested quality, copy directly without re-downloading!
    if let Some((cached_path, entry)) = state.cache.lookup_audio(&track, &q) {
        return local_music::copy_cached_to_download(
            &state.storage,
            &track,
            &cached_path,
            &entry.actual_quality,
        )
        .await;
    }

    let (resolved_url, resolved_headers, resolved_quality) = match stream_url {
        Some(url) if !url.trim().is_empty() => (url, headers.unwrap_or_default(), q),
        _ => {
            let info = state
                .music_engine
                .get_url(&track, &q, &state.audio_proxy)
                .await?;
            (info.url, info.headers, info.quality)
        }
    };

    local_music::download_track_to_disk(
        &state.storage,
        &track,
        &resolved_url,
        &resolved_headers,
        &resolved_quality,
    )
    .await
}

#[tauri::command]
pub fn downloads_list(state: State<'_, AppState>) -> Result<Vec<DownloadRecord>, String> {
    Ok(state.storage.list_downloads())
}

/* ---- Cache & Cleanup Commands ---- */

#[tauri::command]
pub async fn cache_lookup_audio(
    state: State<'_, AppState>,
    track: Track,
    quality: Option<String>,
) -> Result<Option<StreamInfo>, String> {
    let q = quality.unwrap_or_else(|| state.storage.get_settings().quality);
    if let Some((path, entry)) = state.cache.lookup_audio(&track, &q) {
        state
            .cache
            .set_protected_track(Some(make_track_key(&track)));
        let local_path = path.to_string_lossy().to_string();
        let proxy_url = state
            .audio_proxy
            .register(local_path.clone(), HashMap::new())
            .await;
        return Ok(Some(StreamInfo {
            url: local_path,
            proxy_url,
            quality: entry.actual_quality,
            source: entry.actual_source,
            headers: HashMap::new(),
            cached: true,
        }));
    }
    Ok(None)
}

#[tauri::command]
pub fn cache_lookup_lyric(
    state: State<'_, AppState>,
    track: Track,
) -> Result<Option<LyricData>, String> {
    Ok(state.cache.lookup_lyric(&track))
}

#[tauri::command]
pub fn cache_save_lyric(
    state: State<'_, AppState>,
    track: Track,
    lyric: LyricData,
) -> Result<(), String> {
    if state.storage.get_settings().cache_enabled {
        state.cache.save_lyric(&track, &lyric)?;
    }
    Ok(())
}

#[tauri::command]
pub fn cache_invalidate_track(state: State<'_, AppState>, track: Track) -> Result<(), String> {
    state.cache.invalidate_track_audio(&track);
    Ok(())
}

#[tauri::command]
pub async fn cache_prefetch_track(
    state: State<'_, AppState>,
    track: Track,
    quality: Option<String>,
    resolved_url: Option<String>,
    headers: Option<HashMap<String, String>>,
) -> Result<bool, String> {
    let settings = state.storage.get_settings();
    if !settings.cache_enabled || !settings.prefetch_next || track.source == "local" {
        return Ok(false);
    }
    let q = quality.unwrap_or_else(|| settings.quality.clone());

    // Pre-cache lyrics if not yet cached
    if state.cache.lookup_lyric(&track).is_none() {
        let engine = state.music_engine.clone();
        let cache = state.cache.clone();
        let t_lyric = track.clone();
        tokio::spawn(async move {
            if let Ok(lyric) = engine.get_lyric(&t_lyric).await {
                if !lyric.lyric.trim().is_empty() {
                    let _ = cache.save_lyric(&t_lyric, &lyric);
                }
            }
        });
    }

    if state.cache.has_audio_cached(&track, &q) {
        return Ok(true);
    }

    if let Some(url) = resolved_url.filter(|u| !u.trim().is_empty()) {
        state.cache.schedule_audio_cache(
            track.clone(),
            q.clone(),
            q,
            track.source.clone(),
            url,
            headers.unwrap_or_default(),
            settings.cache_max_mb,
        );
        return Ok(true);
    }

    let engine = state.music_engine.clone();
    let proxy = state.audio_proxy.clone();
    let cache = state.cache.clone();
    let max_mb = settings.cache_max_mb;
    tokio::spawn(async move {
        if let Ok(info) = engine.get_url(&track, &q, &proxy).await {
            cache.schedule_audio_cache(
                track,
                q,
                info.quality,
                info.source,
                info.url,
                info.headers,
                max_mb,
            );
        }
    });

    Ok(true)
}

#[tauri::command]
pub fn cache_get_stats(state: State<'_, AppState>) -> Result<CacheStats, String> {
    let settings = state.storage.get_settings();
    Ok(state
        .cache
        .get_stats(settings.cache_enabled, settings.cache_max_mb))
}

#[tauri::command]
pub fn cache_list_entries(state: State<'_, AppState>) -> Result<Vec<CachedAudioEntry>, String> {
    Ok(state.cache.list_audio_entries())
}

#[tauri::command]
pub fn cache_cached_keys(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    Ok(state.cache.cached_track_keys())
}

#[tauri::command]
pub fn cache_remove_entry(
    state: State<'_, AppState>,
    cache_key: String,
) -> Result<CacheStats, String> {
    state.cache.remove_audio_entry(&cache_key)?;
    let settings = state.storage.get_settings();
    Ok(state
        .cache
        .get_stats(settings.cache_enabled, settings.cache_max_mb))
}

#[tauri::command]
pub fn cache_clear(state: State<'_, AppState>, scope: String) -> Result<CacheStats, String> {
    state.cache.clear(&scope)?;
    let settings = state.storage.get_settings();
    Ok(state
        .cache
        .get_stats(settings.cache_enabled, settings.cache_max_mb))
}

#[tauri::command]
pub fn cache_open_dir(state: State<'_, AppState>) -> Result<(), String> {
    let dir = state.cache.cache_dir();
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(dir)
            .spawn()
            .map_err(|e| format!("Failed to open cache folder: {e}"))?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(dir)
            .spawn()
            .map_err(|e| format!("Failed to open cache folder: {e}"))?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(dir)
            .spawn()
            .map_err(|e| format!("Failed to open cache folder: {e}"))?;
    }
    Ok(())
}

/* ---- Application Update Commands ---- */

#[tauri::command]
pub fn update_get_version() -> Result<String, String> {
    Ok(updater::current_app_version().to_string())
}

#[tauri::command]
pub async fn update_check(state: State<'_, AppState>) -> Result<UpdateInfo, String> {
    updater::check_for_updates(&state.http_client).await
}

#[tauri::command]
pub async fn update_download_and_install(
    state: State<'_, AppState>,
    download_url: String,
    asset_name: Option<String>,
) -> Result<String, String> {
    updater::download_and_install_update(&state.http_client, &download_url, asset_name.as_deref())
        .await
}

#[tauri::command]
pub fn update_open_url(url: Option<String>) -> Result<(), String> {
    let target = url
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(updater::github_repo_html_url);
    updater::open_external_url(&target)
}
