use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use tauri::State;

use crate::audio_proxy::AudioProxy;
use crate::backup;
use crate::cache::{make_track_key, CacheManager};
use crate::http_utils;
use crate::local_music;
use crate::models::{
    AppSettings, AudioProbeResult, BackupApplySummary, BackupImportMode, BackupInspectResult,
    BackupScopeSelection, CacheStats, CachedAudioEntry, ChartInfo, DownloadRecord, LibraryState,
    LxSourceMeta, LyricData, PlayerRuntimeStatus, PlaylistDetail, PlaylistSummary,
    ProxyHttpRequest, ProxyHttpResponse, SearchResult, StreamInfo, Track, TrackPlayStat, UpdateInfo,
    UserPlaylist, WebDavConfig, WebDavDownloadResult, WebDavTestResult, WebDavUploadResult,
};
use crate::sources::MusicEngine;
use crate::storage::{now_epoch_secs, Storage};
use crate::updater;

pub struct AppState {
    pub storage: Storage,
    pub cache: CacheManager,
    pub audio_proxy: AudioProxy,
    pub music_engine: MusicEngine,
    pub http_client: reqwest::Client,
    pub player_status: Arc<RwLock<PlayerRuntimeStatus>>,
}

fn sync_library_membership(state: &AppState) {
    let keys = state.storage.protected_library_track_keys();
    state.cache.set_protected_library_keys(keys.clone());
    state.cache.prune_library_downloads(&keys);
}

fn promote_all_library_tracks_from_regular(state: &AppState) -> usize {
    let lib = state.storage.get_library();
    let mut tracks = lib.favorites;
    for pl in lib.playlists {
        tracks.extend(pl.tracks);
    }
    let adopted = state.cache.adopt_existing_library_files(&tracks);
    adopted + state.cache.promote_tracks_from_regular_cache(&tracks)
}

fn open_folder_in_os(dir: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(dir)
            .spawn()
            .map_err(|e| format!("Failed to open folder: {e}"))?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(dir)
            .spawn()
            .map_err(|e| format!("Failed to open folder: {e}"))?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(dir)
            .spawn()
            .map_err(|e| format!("Failed to open folder: {e}"))?;
    }
    Ok(())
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
    skip_cache: Option<bool>,
) -> Result<StreamInfo, String> {
    let settings = state.storage.get_settings();
    let q = quality.unwrap_or_else(|| settings.quality.clone());

    state
        .cache
        .set_protected_track(Some(make_track_key(&track)));

    // 1. Serve directly from disk cache when available (zero re-parsing)
    if !skip_cache.unwrap_or(false) {
        if settings.library_download_cache_enabled {
            if let Some((path, entry)) = state.cache.lookup_library_audio(&track) {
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
                    cache_kind: Some("library".to_string()),
                });
            }
        }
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
                cache_kind: Some("regular".to_string()),
            });
        }
    }

    // 2. Resolve online stream and trigger automatic background caching
    let info = state
        .music_engine
        .get_url(&track, &q, &state.audio_proxy)
        .await?;

    if settings.library_download_cache_enabled && state.cache.is_library_track(&track) {
        state.cache.schedule_library_audio_cache(
            track,
            q,
            info.quality.clone(),
            info.source.clone(),
            info.url.clone(),
            info.headers.clone(),
        );
    } else if settings.cache_enabled {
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
        let q = quality.unwrap_or_else(|| settings.quality.clone());
        let src = actual_source.unwrap_or_else(|| t.source.clone());
        if settings.library_download_cache_enabled && state.cache.is_library_track(&t) {
            state.cache.schedule_library_audio_cache(
                t,
                q.clone(),
                q,
                src,
                url,
                hdrs,
            );
        } else if settings.cache_enabled {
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
    Ok(http_utils::probe_audio_stream(&state.http_client, &url, headers.as_ref()).await)
}

#[tauri::command]
pub async fn http_proxy_request(
    state: State<'_, AppState>,
    req: ProxyHttpRequest,
) -> Result<ProxyHttpResponse, String> {
    http_utils::execute_http_proxy(&state.http_client, req).await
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
    let script_text = http_utils::fetch_text_resilient(&state.http_client, &url, Duration::from_secs(20))
        .await
        .map_err(|e| format!("Failed to fetch LX script URL: {e}"))?;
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
pub fn lx_sources_set_active_list(
    state: State<'_, AppState>,
    ids: Vec<String>,
) -> Result<Vec<String>, String> {
    state.storage.set_active_lx_sources(ids)
}

#[tauri::command]
pub fn lx_sources_reorder(
    state: State<'_, AppState>,
    ordered_ids: Vec<String>,
) -> Result<Vec<LxSourceMeta>, String> {
    state.storage.reorder_lx_sources(ordered_ids)
}

#[tauri::command]
pub fn lx_source_set_primary(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<LxSourceMeta>, String> {
    state.storage.set_primary_lx_source(&id)
}

#[tauri::command]
pub fn lx_source_get_script(state: State<'_, AppState>, id: String) -> Result<String, String> {
    state.storage.get_lx_source_script(&id)
}

#[tauri::command]
pub fn library_load(state: State<'_, AppState>) -> Result<LibraryState, String> {
    let lib = state.storage.get_library();
    let mut tracks = lib.favorites.clone();
    for pl in &lib.playlists {
        tracks.extend(pl.tracks.clone());
    }
    let _ = state.cache.adopt_existing_library_files(&tracks);
    sync_library_membership(&state);
    Ok(lib)
}

#[tauri::command]
pub fn library_toggle_favorite(state: State<'_, AppState>, track: Track) -> Result<bool, String> {
    let res = state.storage.toggle_favorite(track.clone())?;
    sync_library_membership(&state);
    if res && state.storage.get_settings().library_download_cache_enabled {
        let _ = state.cache.promote_from_regular_cache(&track);
    }
    Ok(res)
}

#[tauri::command]
pub fn library_create_playlist(
    state: State<'_, AppState>,
    name: String,
    description: Option<String>,
    cover_url: Option<String>,
    pinned: Option<bool>,
    tracks: Option<Vec<Track>>,
) -> Result<UserPlaylist, String> {
    let res = state.storage.create_playlist_with_meta(
        name,
        description,
        cover_url,
        pinned.unwrap_or(false),
        tracks.unwrap_or_default(),
    )?;
    sync_library_membership(&state);
    if !res.tracks.is_empty() && state.storage.get_settings().library_download_cache_enabled {
        let _ = state.cache.promote_tracks_from_regular_cache(&res.tracks);
    }
    Ok(res)
}

#[tauri::command]
pub fn library_rename_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
    new_name: String,
) -> Result<UserPlaylist, String> {
    state.storage.rename_playlist(&playlist_id, new_name)
}

#[tauri::command]
pub fn library_update_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
    name: String,
    description: Option<String>,
    cover_url: Option<String>,
    pinned: Option<bool>,
) -> Result<UserPlaylist, String> {
    state
        .storage
        .update_playlist(&playlist_id, name, description, cover_url, pinned)
}

#[tauri::command]
pub fn library_duplicate_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
    new_name: Option<String>,
) -> Result<UserPlaylist, String> {
    state.storage.duplicate_playlist(&playlist_id, new_name)
}

#[tauri::command]
pub fn library_reorder_playlists(
    state: State<'_, AppState>,
    ordered_ids: Vec<String>,
) -> Result<Vec<UserPlaylist>, String> {
    state.storage.reorder_playlists(ordered_ids)
}

#[tauri::command]
pub fn library_add_tracks_to_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
    tracks: Vec<Track>,
) -> Result<UserPlaylist, String> {
    let added_tracks = tracks.clone();
    let (res, _, _) = state
        .storage
        .add_tracks_to_playlist(&playlist_id, tracks)?;
    sync_library_membership(&state);
    if state.storage.get_settings().library_download_cache_enabled {
        let _ = state.cache.promote_tracks_from_regular_cache(&added_tracks);
    }
    Ok(res)
}

#[tauri::command]
pub fn library_remove_tracks_from_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
    keys: Vec<String>,
) -> Result<UserPlaylist, String> {
    let (res, _) = state
        .storage
        .remove_tracks_from_playlist(&playlist_id, &keys)?;
    sync_library_membership(&state);
    Ok(res)
}

#[tauri::command]
pub fn library_clear_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
) -> Result<UserPlaylist, String> {
    let res = state.storage.clear_playlist(&playlist_id)?;
    sync_library_membership(&state);
    Ok(res)
}

#[tauri::command]
pub fn library_dedup_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
) -> Result<UserPlaylist, String> {
    let (res, _) = state.storage.dedup_playlist(&playlist_id)?;
    sync_library_membership(&state);
    Ok(res)
}

#[tauri::command]
pub fn library_sort_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
    sort_by: String,
    descending: bool,
) -> Result<UserPlaylist, String> {
    state
        .storage
        .sort_playlist(&playlist_id, &sort_by, descending)
}

#[tauri::command]
pub fn library_move_playlist_track(
    state: State<'_, AppState>,
    playlist_id: String,
    track_key: String,
    direction: String,
) -> Result<UserPlaylist, String> {
    state
        .storage
        .move_playlist_track(&playlist_id, &track_key, &direction)
}

#[tauri::command]
pub fn library_delete_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
) -> Result<bool, String> {
    let res = state.storage.delete_playlist(&playlist_id)?;
    sync_library_membership(&state);
    Ok(res)
}

#[tauri::command]
pub fn library_add_to_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
    track: Track,
) -> Result<UserPlaylist, String> {
    let res = state.storage.add_to_playlist(&playlist_id, track.clone())?;
    sync_library_membership(&state);
    if state.storage.get_settings().library_download_cache_enabled {
        let _ = state.cache.promote_from_regular_cache(&track);
    }
    Ok(res)
}

#[tauri::command]
pub fn library_remove_from_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
    track_id: String,
    source: Option<String>,
) -> Result<UserPlaylist, String> {
    let res = state
        .storage
        .remove_from_playlist(&playlist_id, &track_id, source.as_deref().unwrap_or(""))?;
    sync_library_membership(&state);
    Ok(res)
}

#[tauri::command]
pub fn library_replace_track(
    state: State<'_, AppState>,
    old_id: String,
    old_source: String,
    new_track: Track,
) -> Result<LibraryState, String> {
    let res = state
        .storage
        .replace_library_track(&old_id, &old_source, new_track.clone())?;
    sync_library_membership(&state);
    if state.storage.get_settings().library_download_cache_enabled {
        let _ = state.cache.promote_from_regular_cache(&new_track);
    }
    Ok(res)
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
    if saved.library_download_cache_enabled {
        let _ = promote_all_library_tracks_from_regular(&state);
    }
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
    let settings = state.storage.get_settings();
    let q = quality.unwrap_or_else(|| settings.quality.clone());

    // Fast path: if already in library download cache or regular cache, copy directly without re-downloading!
    if settings.library_download_cache_enabled {
        if let Some((cached_path, entry)) = state.cache.lookup_library_audio(&track) {
            return local_music::copy_cached_to_download(
                &state.storage,
                &track,
                &cached_path,
                &entry.actual_quality,
            )
            .await;
        }
    }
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

/* ---- Play Statistics Commands ---- */

#[tauri::command]
pub fn stats_record_play(
    state: State<'_, AppState>,
    track: Track,
    played_ms: Option<u64>,
) -> Result<TrackPlayStat, String> {
    state
        .storage
        .record_play(&track, played_ms.unwrap_or(0))
}

#[tauri::command]
pub fn stats_list(state: State<'_, AppState>) -> Result<Vec<TrackPlayStat>, String> {
    Ok(state.storage.play_stats())
}

#[tauri::command]
pub fn stats_clear(state: State<'_, AppState>) -> Result<(), String> {
    state.storage.clear_play_stats()
}

/* ---- Cache & Cleanup Commands ---- */

#[tauri::command]
pub async fn cache_lookup_audio(
    state: State<'_, AppState>,
    track: Track,
    quality: Option<String>,
) -> Result<Option<StreamInfo>, String> {
    let settings = state.storage.get_settings();
    let q = quality.unwrap_or_else(|| settings.quality.clone());

    if settings.library_download_cache_enabled {
        if let Some((path, entry)) = state.cache.lookup_library_audio(&track) {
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
                cache_kind: Some("library".to_string()),
            }));
        }
    }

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
            cache_kind: Some("regular".to_string()),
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

    let is_lib = settings.library_download_cache_enabled && state.cache.is_library_track(&track);
    if is_lib && state.cache.has_library_audio(&track) {
        return Ok(true);
    }
    if !is_lib && state.cache.has_audio_cached(&track, &q) {
        return Ok(true);
    }

    if let Some(url) = resolved_url.filter(|u| !u.trim().is_empty()) {
        if is_lib {
            state.cache.schedule_library_audio_cache(
                track.clone(),
                q.clone(),
                q,
                track.source.clone(),
                url,
                headers.unwrap_or_default(),
            );
        } else {
            state.cache.schedule_audio_cache(
                track.clone(),
                q.clone(),
                q,
                track.source.clone(),
                url,
                headers.unwrap_or_default(),
                settings.cache_max_mb,
            );
        }
        return Ok(true);
    }

    let engine = state.music_engine.clone();
    let proxy = state.audio_proxy.clone();
    let cache = state.cache.clone();
    let max_mb = settings.cache_max_mb;
    tokio::spawn(async move {
        if let Ok(info) = engine.get_url(&track, &q, &proxy).await {
            if is_lib {
                cache.schedule_library_audio_cache(
                    track,
                    q,
                    info.quality,
                    info.source,
                    info.url,
                    info.headers,
                );
            } else {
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
        }
    });

    Ok(true)
}

#[tauri::command]
pub async fn cache_library_ensure_track(
    state: State<'_, AppState>,
    track: Track,
    quality: Option<String>,
    resolved_url: Option<String>,
    headers: Option<HashMap<String, String>>,
) -> Result<bool, String> {
    let settings = state.storage.get_settings();
    if !settings.library_download_cache_enabled || track.source.eq_ignore_ascii_case("local") {
        return Ok(false);
    }
    if !state.cache.is_library_track(&track) {
        sync_library_membership(&state);
        if !state.cache.is_library_track(&track) {
            return Ok(false);
        }
    }
    if state.cache.has_library_audio(&track) {
        return Ok(true);
    }
    if state.cache.promote_from_regular_cache(&track).is_some() {
        return Ok(true);
    }

    let q = quality.unwrap_or_else(|| settings.quality.clone());

    // Also pre-cache lyrics for offline enjoyment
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

    if let Some(url) = resolved_url.filter(|u| !u.trim().is_empty()) {
        state.cache.schedule_library_audio_cache(
            track.clone(),
            q.clone(),
            q,
            track.source.clone(),
            url,
            headers.unwrap_or_default(),
        );
        return Ok(true);
    }

    let engine = state.music_engine.clone();
    let proxy = state.audio_proxy.clone();
    let cache = state.cache.clone();
    tokio::spawn(async move {
        if let Ok(info) = engine.get_url(&track, &q, &proxy).await {
            cache.schedule_library_audio_cache(
                track,
                q,
                info.quality,
                info.source,
                info.url,
                info.headers,
            );
        }
    });

    Ok(true)
}

#[tauri::command]
pub fn cache_library_list_entries(state: State<'_, AppState>) -> Result<Vec<CachedAudioEntry>, String> {
    Ok(state.cache.list_library_audio_entries())
}

#[tauri::command]
pub fn cache_library_cached_keys(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    Ok(state.cache.library_cached_track_keys())
}

#[tauri::command]
pub fn cache_library_remove_entry(
    state: State<'_, AppState>,
    track_key: String,
) -> Result<CacheStats, String> {
    state.cache.remove_library_audio_entry(&track_key)?;
    let settings = state.storage.get_settings();
    Ok(state.cache.get_stats_full(
        settings.cache_enabled,
        settings.cache_max_mb,
        settings.library_download_cache_enabled,
    ))
}

#[tauri::command]
pub fn cache_library_open_dir(state: State<'_, AppState>) -> Result<(), String> {
    open_folder_in_os(&state.cache.library_download_dir())
}

#[tauri::command]
pub fn cache_library_promote_existing(state: State<'_, AppState>) -> Result<usize, String> {
    if !state.storage.get_settings().library_download_cache_enabled {
        return Ok(0);
    }
    Ok(promote_all_library_tracks_from_regular(&state))
}

#[tauri::command]
pub fn cache_get_stats(state: State<'_, AppState>) -> Result<CacheStats, String> {
    let settings = state.storage.get_settings();
    Ok(state.cache.get_stats_full(
        settings.cache_enabled,
        settings.cache_max_mb,
        settings.library_download_cache_enabled,
    ))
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
    Ok(state.cache.get_stats_full(
        settings.cache_enabled,
        settings.cache_max_mb,
        settings.library_download_cache_enabled,
    ))
}

#[tauri::command]
pub fn cache_clear(
    state: State<'_, AppState>,
    scope: String,
    preserve_library: Option<bool>,
) -> Result<CacheStats, String> {
    let settings = state.storage.get_settings();
    let keep = preserve_library.unwrap_or(settings.protect_favorite_cache);
    if scope.trim().eq_ignore_ascii_case("library_downloads") {
        state.cache.clear_library_downloads()?;
    } else if keep {
        let protected = state.storage.protected_library_track_keys();
        state.cache.clear_with_protected(&scope, Some(&protected))?;
    } else {
        state.cache.clear(&scope)?;
    }
    Ok(state.cache.get_stats_full(
        settings.cache_enabled,
        settings.cache_max_mb,
        settings.library_download_cache_enabled,
    ))
}

#[tauri::command]
pub fn cache_open_dir(state: State<'_, AppState>) -> Result<(), String> {
    open_folder_in_os(&state.cache.cache_dir())
}

/* ---- Cache Location (custom cache root + migration) ---- */

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheLocationResult {
    pub cache_dir: String,
    pub library_download_dir: String,
    pub custom_cache_dir: String,
    pub moved_files: usize,
    pub failed_files: usize,
}

#[tauri::command]
pub async fn cache_pick_location(app: tauri::AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let picked = app
        .dialog()
        .file()
        .set_title("选择 Aria 缓存位置")
        .blocking_pick_folder();
    Ok(picked
        .and_then(|path| path.into_path().ok())
        .map(|path| path.to_string_lossy().to_string()))
}

/// Move the whole cache (regular audio/lyrics + library offline cache) to `dir`
/// and persist the choice. `None` / empty resets to the default app-data location.
#[tauri::command]
pub async fn cache_set_location(
    state: State<'_, AppState>,
    dir: Option<String>,
) -> Result<CacheLocationResult, String> {
    let raw = dir.unwrap_or_default();
    let trimmed = raw.trim().to_string();
    let default_root = state.storage.base_dir().to_path_buf();
    let target_root = if trimmed.is_empty() {
        default_root
    } else {
        let candidate = Path::new(&trimmed).to_path_buf();
        if !candidate.is_absolute() {
            return Err("请选择绝对路径作为缓存位置".to_string());
        }
        candidate
    };

    std::fs::create_dir_all(&target_root).map_err(|e| format!("无法创建目标目录：{e}"))?;

    // Refuse to nest the cache inside itself (e.g. picking `<cache>/audio`).
    let current_cache_dir = state.cache.cache_dir();
    let current_library_dir = state.cache.library_download_dir();
    if target_root == current_cache_dir
        || target_root == current_library_dir
        || target_root.starts_with(&current_cache_dir)
        || target_root.starts_with(&current_library_dir)
    {
        return Err("不能把缓存放在当前缓存目录内部".to_string());
    }

    let (moved_files, failed_files) = state.cache.relocate_to_base(&target_root)?;

    let mut settings = state.storage.get_settings();
    settings.cache_dir = if trimmed.is_empty() {
        String::new()
    } else {
        target_root.to_string_lossy().to_string()
    };
    let saved = state.storage.save_settings(settings)?;

    Ok(CacheLocationResult {
        cache_dir: state.cache.cache_dir().to_string_lossy().to_string(),
        library_download_dir: state.cache.library_download_dir().to_string_lossy().to_string(),
        custom_cache_dir: saved.cache_dir,
        moved_files,
        failed_files,
    })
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

/* ---- Backup, Import/Export & WebDAV Sync Commands ---- */

fn sync_cache_after_restore(state: &State<'_, AppState>, summary: &BackupApplySummary) {
    let mut tracks = summary.library.favorites.clone();
    for pl in &summary.library.playlists {
        tracks.extend(pl.tracks.clone());
    }
    let _ = state.cache.adopt_existing_library_files(&tracks);
    sync_library_membership(state);
    if summary.library.settings.library_download_cache_enabled {
        let _ = promote_all_library_tracks_from_regular(state);
    }
    if summary.applied_settings && summary.library.settings.cache_max_mb > 0 {
        state
            .cache
            .evict_to_limit(summary.library.settings.cache_max_mb.saturating_mul(1024 * 1024));
    }
}

#[tauri::command]
pub fn backup_default_export_path(state: State<'_, AppState>) -> Result<String, String> {
    Ok(backup::default_backup_file_path(&state.storage))
}

#[tauri::command]
pub fn backup_export_json(
    state: State<'_, AppState>,
    scopes: BackupScopeSelection,
    include_credentials: bool,
) -> Result<String, String> {
    let bundle = backup::build_bundle(&state.storage, &scopes, include_credentials)?;
    serde_json::to_string_pretty(&bundle).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn backup_export_to_file(
    state: State<'_, AppState>,
    path: String,
    scopes: BackupScopeSelection,
    include_credentials: bool,
) -> Result<BackupInspectResult, String> {
    backup::export_to_file(&state.storage, &path, &scopes, include_credentials)
}

#[tauri::command]
pub fn backup_inspect_json(json_text: String) -> Result<BackupInspectResult, String> {
    let bundle = backup::parse_bundle(&json_text)?;
    Ok(backup::inspect_bundle(&bundle))
}

#[tauri::command]
pub fn backup_inspect_file(path: String) -> Result<BackupInspectResult, String> {
    backup::inspect_file(&path)
}

#[tauri::command]
pub fn backup_import_json(
    state: State<'_, AppState>,
    json_text: String,
    scopes: BackupScopeSelection,
    mode: BackupImportMode,
    preserve_credentials: bool,
) -> Result<BackupApplySummary, String> {
    let bundle = backup::parse_bundle(&json_text)?;
    let summary = backup::apply_bundle(
        &state.storage,
        &bundle,
        &scopes,
        mode,
        preserve_credentials,
    )?;
    sync_cache_after_restore(&state, &summary);
    Ok(summary)
}

#[tauri::command]
pub fn backup_import_file(
    state: State<'_, AppState>,
    path: String,
    scopes: BackupScopeSelection,
    mode: BackupImportMode,
    preserve_credentials: bool,
) -> Result<BackupApplySummary, String> {
    let summary = backup::import_from_file(
        &state.storage,
        &path,
        &scopes,
        mode,
        preserve_credentials,
    )?;
    sync_cache_after_restore(&state, &summary);
    Ok(summary)
}

#[tauri::command]
pub async fn webdav_test(
    state: State<'_, AppState>,
    config: WebDavConfig,
) -> Result<WebDavTestResult, String> {
    backup::webdav_test(&state.http_client, &config).await
}

#[tauri::command]
pub async fn webdav_upload(
    state: State<'_, AppState>,
    config: WebDavConfig,
    scopes: BackupScopeSelection,
    include_credentials: bool,
) -> Result<WebDavUploadResult, String> {
    backup::webdav_upload(
        &state.storage,
        &state.http_client,
        &config,
        &scopes,
        include_credentials,
    )
    .await
}

#[tauri::command]
pub async fn webdav_inspect(
    state: State<'_, AppState>,
    config: WebDavConfig,
) -> Result<BackupInspectResult, String> {
    backup::webdav_inspect(&state.http_client, &config).await
}

#[tauri::command]
pub async fn webdav_download(
    state: State<'_, AppState>,
    config: WebDavConfig,
    scopes: BackupScopeSelection,
    mode: BackupImportMode,
    preserve_credentials: bool,
) -> Result<WebDavDownloadResult, String> {
    let res = backup::webdav_download(
        &state.storage,
        &state.http_client,
        &config,
        &scopes,
        mode,
        preserve_credentials,
    )
    .await?;
    sync_cache_after_restore(&state, &res.summary);
    Ok(res)
}

#[tauri::command]
pub fn player_report_status(
    state: State<'_, AppState>,
    mut status: PlayerRuntimeStatus,
) -> Result<(), String> {
    status.updated_at = now_epoch_secs();
    let mut guard = state.player_status.write().map_err(|e| e.to_string())?;
    *guard = status;
    Ok(())
}
