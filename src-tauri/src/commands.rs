use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

use base64::Engine as _;
use tauri::State;

use crate::audio_proxy::AudioProxy;
use crate::local_music;
use crate::models::{
    AppSettings, ChartInfo, DownloadRecord, LibraryState, LxSourceMeta, LyricData,
    PlaylistDetail, PlaylistSummary, ProxyHttpRequest, ProxyHttpResponse, SearchResult, StreamInfo,
    Track, UserPlaylist,
};
use crate::sources::MusicEngine;
use crate::storage::Storage;

pub struct AppState {
    pub storage: Storage,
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
    state
        .music_engine
        .search(&source, &keyword, page, limit)
        .await
}

#[tauri::command]
pub async fn music_get_charts(
    state: State<'_, AppState>,
    source: String,
) -> Result<Vec<ChartInfo>, String> {
    state.music_engine.get_charts(&source).await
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
    state
        .music_engine
        .get_chart_tracks(&source, &chart_id, page, limit)
        .await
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
    state
        .music_engine
        .get_hot_playlists(&source, page, limit)
        .await
}

#[tauri::command]
pub async fn music_get_playlist_tracks(
    state: State<'_, AppState>,
    source: String,
    playlist_id: String,
) -> Result<PlaylistDetail, String> {
    state
        .music_engine
        .get_playlist_tracks(&source, &playlist_id)
        .await
}

#[tauri::command]
pub async fn music_get_url(
    state: State<'_, AppState>,
    track: Track,
    quality: Option<String>,
) -> Result<StreamInfo, String> {
    let q = quality.unwrap_or_else(|| state.storage.get_settings().quality);
    state
        .music_engine
        .get_url(&track, &q, &state.audio_proxy)
        .await
}

#[tauri::command]
pub async fn music_get_lyric(
    state: State<'_, AppState>,
    track: Track,
) -> Result<LyricData, String> {
    state.music_engine.get_lyric(&track).await
}

#[tauri::command]
pub async fn audio_proxy_register(
    state: State<'_, AppState>,
    url: String,
    headers: Option<HashMap<String, String>>,
) -> Result<String, String> {
    Ok(state
        .audio_proxy
        .register(url, headers.unwrap_or_default())
        .await)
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
    for (k, v) in resp.headers() {
        if let Ok(val) = v.to_str() {
            resp_headers.insert(k.as_str().to_ascii_lowercase(), val.to_string());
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
                body: text.to_string(),
                is_base64: false,
            });
        }
    }

    let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Ok(ProxyHttpResponse {
        status_code,
        headers: resp_headers,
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
pub fn settings_save(
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<AppSettings, String> {
    state.storage.save_settings(settings)
}

#[tauri::command]
pub fn local_scan_folder(
    state: State<'_, AppState>,
    folder: String,
) -> Result<Vec<Track>, String> {
    let tracks = local_music::scan_folder(Path::new(&folder))?;
    state.storage.add_local_folder(&folder)?;
    Ok(tracks)
}

#[tauri::command]
pub fn local_list_tracks(state: State<'_, AppState>) -> Result<Vec<Track>, String> {
    let settings = state.storage.get_settings();
    Ok(local_music::list_all_local_tracks(&settings.local_folders))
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
