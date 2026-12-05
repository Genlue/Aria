use js_sys::{Array, Function, Object, Promise, Reflect};
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::collections::HashMap;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

use crate::types::{
    AppSettings, AudioProbeResult, BackupApplySummary, BackupImportMode, BackupInspectResult,
    BackupScopeSelection, CacheLocationResult, CacheStats, CachedAudioEntry, ChartInfo,
    DownloadRecord, LibraryState, LxInitResult, LxResolvedUrl, LxSourceMeta, LyricData,
    PlayerRuntimeStatus, PlaylistDetail, PlaylistSummary, SearchResult, StreamInfo, Track,
    TrackPlayStat, UpdateInfo, UserPlaylist, WebDavConfig, WebDavDownloadResult, WebDavTestResult,
    WebDavUploadResult,
};

fn global_window() -> Option<web_sys::Window> {
    web_sys::window()
}

pub fn has_tauri() -> bool {
    let Some(win) = global_window() else {
        return false;
    };
    let Ok(tauri) = Reflect::get(&win, &JsValue::from_str("__TAURI__")) else {
        return false;
    };
    if tauri.is_undefined() || tauri.is_null() {
        return false;
    }
    let Ok(core) = Reflect::get(&tauri, &JsValue::from_str("core")) else {
        return false;
    };
    if core.is_undefined() || core.is_null() {
        return false;
    }
    Reflect::get(&core, &JsValue::from_str("invoke"))
        .map(|f| f.is_function())
        .unwrap_or(false)
}

async fn tauri_invoke_raw(cmd: &str, args: JsValue) -> Result<JsValue, String> {
    let win = global_window().ok_or_else(|| "No browser window".to_string())?;
    let tauri = Reflect::get(&win, &JsValue::from_str("__TAURI__"))
        .map_err(|_| "Tauri runtime unavailable".to_string())?;
    if tauri.is_undefined() || tauri.is_null() {
        return Err("Tauri runtime unavailable (browser preview mode)".to_string());
    }
    let core = Reflect::get(&tauri, &JsValue::from_str("core"))
        .map_err(|_| "Tauri core unavailable".to_string())?;
    let invoke_val = Reflect::get(&core, &JsValue::from_str("invoke"))
        .map_err(|_| "Tauri invoke unavailable".to_string())?;
    let invoke_fn: Function = invoke_val
        .dyn_into()
        .map_err(|_| "Tauri invoke is not a function".to_string())?;

    let promise_val = invoke_fn
        .call2(&core, &JsValue::from_str(cmd), &args)
        .map_err(js_err_to_string)?;
    let promise: Promise = promise_val.dyn_into().map_err(js_err_to_string)?;
    JsFuture::from(promise).await.map_err(js_err_to_string)
}

fn to_js_value<T: Serialize + ?Sized>(val: &T) -> Result<JsValue, String> {
    let serializer = serde_wasm_bindgen::Serializer::new().serialize_maps_as_objects(true);
    val.serialize(&serializer).map_err(|e| e.to_string())
}

pub async fn invoke<A: Serialize, R: DeserializeOwned>(cmd: &str, args: &A) -> Result<R, String> {
    let js_args = to_js_value(args)?;
    let res = tauri_invoke_raw(cmd, js_args).await?;
    serde_wasm_bindgen::from_value(res).map_err(|e| format!("Decode '{cmd}' failed: {e}"))
}

pub async fn invoke_empty<R: DeserializeOwned>(cmd: &str) -> Result<R, String> {
    let obj = Object::new();
    let res = tauri_invoke_raw(cmd, obj.into()).await?;
    serde_wasm_bindgen::from_value(res).map_err(|e| format!("Decode '{cmd}' failed: {e}"))
}

fn js_err_to_string(err: JsValue) -> String {
    if let Some(s) = err.as_string() {
        return s;
    }
    if let Ok(msg) = Reflect::get(&err, &JsValue::from_str("message")) {
        if let Some(s) = msg.as_string() {
            return s;
        }
    }
    format!("{err:?}")
}

/* ---- Window Controls ---- */

pub async fn window_minimize() {
    let _: Result<serde_json::Value, _> = invoke_empty("window_minimize").await;
}

pub async fn window_toggle_maximize() -> Option<bool> {
    invoke_empty::<bool>("window_toggle_maximize").await.ok()
}

pub async fn window_close() {
    let _: Result<serde_json::Value, _> = invoke_empty("window_close").await;
}

/* ---- Music API Commands ---- */

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SearchArgs<'a> {
    source: &'a str,
    keyword: &'a str,
    page: Option<u32>,
    limit: Option<u32>,
}

pub async fn music_search(
    source: &str,
    keyword: &str,
    page: u32,
    limit: u32,
) -> Result<SearchResult, String> {
    if !has_tauri() {
        return Ok(SearchResult {
            tracks: demo_tracks(),
            total: 4,
            page,
            limit,
            source: source.to_string(),
        });
    }
    invoke(
        "music_search",
        &SearchArgs {
            source,
            keyword,
            page: Some(page),
            limit: Some(limit),
        },
    )
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SourceArgs<'a> {
    source: &'a str,
}

pub async fn music_get_charts(source: &str) -> Result<Vec<ChartInfo>, String> {
    if !has_tauri() {
        return Ok(demo_charts(source));
    }
    invoke("music_get_charts", &SourceArgs { source }).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ChartTracksArgs<'a> {
    source: &'a str,
    chart_id: &'a str,
    page: Option<u32>,
    limit: Option<u32>,
}

pub async fn music_get_chart_tracks(
    source: &str,
    chart_id: &str,
    page: u32,
    limit: u32,
) -> Result<SearchResult, String> {
    if !has_tauri() {
        return Ok(SearchResult {
            tracks: demo_tracks(),
            total: 4,
            page,
            limit,
            source: source.to_string(),
        });
    }
    invoke(
        "music_get_chart_tracks",
        &ChartTracksArgs {
            source,
            chart_id,
            page: Some(page),
            limit: Some(limit),
        },
    )
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HotPlaylistsArgs<'a> {
    source: &'a str,
    page: Option<u32>,
    limit: Option<u32>,
}

pub async fn music_get_hot_playlists(
    source: &str,
    page: u32,
    limit: u32,
) -> Result<Vec<PlaylistSummary>, String> {
    if !has_tauri() {
        return Ok(demo_playlists(source));
    }
    invoke(
        "music_get_hot_playlists",
        &HotPlaylistsArgs {
            source,
            page: Some(page),
            limit: Some(limit),
        },
    )
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PlaylistTracksArgs<'a> {
    source: &'a str,
    playlist_id: &'a str,
}

pub async fn music_get_playlist_tracks(
    source: &str,
    playlist_id: &str,
) -> Result<PlaylistDetail, String> {
    if !has_tauri() {
        return Ok(PlaylistDetail {
            summary: PlaylistSummary {
                id: playlist_id.to_string(),
                source: source.to_string(),
                name: "精选示例歌单".to_string(),
                creator: "Aria".to_string(),
                cover_url: None,
                play_count: 128_000,
                track_count: 4,
            },
            tracks: demo_tracks(),
        });
    }
    invoke(
        "music_get_playlist_tracks",
        &PlaylistTracksArgs {
            source,
            playlist_id,
        },
    )
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GetUrlArgs<'a> {
    track: &'a Track,
    quality: Option<&'a str>,
    skip_cache: Option<bool>,
}

pub async fn music_find_fallback_candidates(track: &Track) -> Result<Vec<Track>, String> {
    if !has_tauri() {
        return Ok(Vec::new());
    }
    invoke("music_find_fallback_candidates", &TrackOnlyArgs { track }).await
}

pub async fn music_get_url(track: &Track, quality: Option<&str>) -> Result<StreamInfo, String> {
    invoke(
        "music_get_url",
        &GetUrlArgs {
            track,
            quality,
            skip_cache: None,
        },
    )
    .await
}

pub async fn music_get_url_uncached(
    track: &Track,
    quality: Option<&str>,
) -> Result<StreamInfo, String> {
    invoke(
        "music_get_url",
        &GetUrlArgs {
            track,
            quality,
            skip_cache: Some(true),
        },
    )
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TrackOnlyArgs<'a> {
    track: &'a Track,
}

pub async fn music_get_lyric(track: &Track) -> Result<LyricData, String> {
    if !has_tauri() {
        return Ok(LyricData {
            lyric: "[00:00.00]Aria Liquid Glass Player\n[00:04.00]浏览器预览模式示例歌词\n[00:08.50]请在桌面端运行获取完整音源".to_string(),
            tlyric: None,
            rlyric: None,
        });
    }
    invoke("music_get_lyric", &TrackOnlyArgs { track }).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RegisterProxyArgs<'a> {
    url: &'a str,
    headers: Option<&'a HashMap<String, String>>,
    track: Option<&'a Track>,
    quality: Option<&'a str>,
    actual_source: Option<&'a str>,
}

pub async fn audio_proxy_register(
    url: &str,
    headers: Option<&HashMap<String, String>>,
    track: Option<&Track>,
    quality: Option<&str>,
    actual_source: Option<&str>,
) -> Result<String, String> {
    if !has_tauri() {
        return Ok(url.to_string());
    }
    invoke(
        "audio_proxy_register",
        &RegisterProxyArgs {
            url,
            headers,
            track,
            quality,
            actual_source,
        },
    )
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProbeUrlArgs<'a> {
    url: &'a str,
    headers: Option<&'a HashMap<String, String>>,
}

pub async fn audio_probe_url(
    url: &str,
    headers: Option<&HashMap<String, String>>,
) -> Result<AudioProbeResult, String> {
    if !has_tauri() {
        return Ok(AudioProbeResult {
            ok: url.starts_with("http://") || url.starts_with("https://"),
            status_code: 200,
            content_type: "audio/mpeg".to_string(),
            total_bytes: 0,
            error: None,
        });
    }
    invoke("audio_probe_url", &ProbeUrlArgs { url, headers }).await
}

/* ---- Cache & Cleanup Commands ---- */

pub async fn cache_lookup_audio(
    track: &Track,
    quality: Option<&str>,
) -> Result<Option<StreamInfo>, String> {
    if !has_tauri() {
        return Ok(None);
    }
    invoke(
        "cache_lookup_audio",
        &GetUrlArgs {
            track,
            quality,
            skip_cache: None,
        },
    )
    .await
}

pub async fn cache_lookup_lyric(track: &Track) -> Result<Option<LyricData>, String> {
    if !has_tauri() {
        return Ok(None);
    }
    invoke("cache_lookup_lyric", &TrackOnlyArgs { track }).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SaveLyricArgs<'a> {
    track: &'a Track,
    lyric: &'a LyricData,
}

pub async fn cache_save_lyric(track: &Track, lyric: &LyricData) -> Result<(), String> {
    if !has_tauri() {
        return Ok(());
    }
    invoke("cache_save_lyric", &SaveLyricArgs { track, lyric }).await
}

pub async fn cache_invalidate_track(track: &Track) -> Result<(), String> {
    if !has_tauri() {
        return Ok(());
    }
    invoke("cache_invalidate_track", &TrackOnlyArgs { track }).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PrefetchArgs<'a> {
    track: &'a Track,
    quality: Option<&'a str>,
    resolved_url: Option<&'a str>,
    headers: Option<&'a HashMap<String, String>>,
}

pub async fn cache_prefetch_track(
    track: &Track,
    quality: Option<&str>,
    resolved_url: Option<&str>,
) -> Result<bool, String> {
    if !has_tauri() {
        return Ok(false);
    }
    invoke(
        "cache_prefetch_track",
        &PrefetchArgs {
            track,
            quality,
            resolved_url,
            headers: None,
        },
    )
    .await
}

pub async fn cache_get_stats() -> Result<CacheStats, String> {
    if !has_tauri() {
        return Ok(CacheStats::default());
    }
    invoke_empty("cache_get_stats").await
}

pub async fn cache_list_entries() -> Result<Vec<CachedAudioEntry>, String> {
    if !has_tauri() {
        return Ok(Vec::new());
    }
    invoke_empty("cache_list_entries").await
}

pub async fn cache_cached_keys() -> Result<Vec<String>, String> {
    if !has_tauri() {
        return Ok(Vec::new());
    }
    invoke_empty("cache_cached_keys").await
}

pub async fn cache_pick_location() -> Result<Option<String>, String> {
    if !has_tauri() {
        return Ok(None);
    }
    invoke_empty("cache_pick_location").await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SetCacheLocationArgs<'a> {
    dir: Option<&'a str>,
}

pub async fn cache_set_location(dir: Option<&str>) -> Result<CacheLocationResult, String> {
    if !has_tauri() {
        return Err("Tauri runtime unavailable".to_string());
    }
    invoke("cache_set_location", &SetCacheLocationArgs { dir }).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RemoveCacheEntryArgs<'a> {
    cache_key: &'a str,
}

pub async fn cache_remove_entry(cache_key: &str) -> Result<CacheStats, String> {
    if !has_tauri() {
        return Ok(CacheStats::default());
    }
    invoke("cache_remove_entry", &RemoveCacheEntryArgs { cache_key }).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ClearCacheArgs<'a> {
    scope: &'a str,
    preserve_library: Option<bool>,
}

pub async fn cache_clear(scope: &str, preserve_library: Option<bool>) -> Result<CacheStats, String> {
    if !has_tauri() {
        return Ok(CacheStats::default());
    }
    invoke(
        "cache_clear",
        &ClearCacheArgs {
            scope,
            preserve_library,
        },
    )
    .await
}

pub async fn cache_open_dir() -> Result<(), String> {
    if !has_tauri() {
        return Ok(());
    }
    let _: serde_json::Value = invoke_empty("cache_open_dir").await?;
    Ok(())
}

pub async fn cache_library_ensure_track(
    track: &Track,
    quality: Option<&str>,
    resolved_url: Option<&str>,
) -> Result<bool, String> {
    if !has_tauri() {
        return Ok(false);
    }
    invoke(
        "cache_library_ensure_track",
        &PrefetchArgs {
            track,
            quality,
            resolved_url,
            headers: None,
        },
    )
    .await
}

pub async fn cache_library_list_entries() -> Result<Vec<CachedAudioEntry>, String> {
    if !has_tauri() {
        return Ok(Vec::new());
    }
    invoke_empty("cache_library_list_entries").await
}

pub async fn cache_library_cached_keys() -> Result<Vec<String>, String> {
    if !has_tauri() {
        return Ok(Vec::new());
    }
    invoke_empty("cache_library_cached_keys").await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RemoveLibraryCacheEntryArgs<'a> {
    track_key: &'a str,
}

pub async fn cache_library_remove_entry(track_key: &str) -> Result<CacheStats, String> {
    if !has_tauri() {
        return Ok(CacheStats::default());
    }
    invoke(
        "cache_library_remove_entry",
        &RemoveLibraryCacheEntryArgs { track_key },
    )
    .await
}

pub async fn cache_library_open_dir() -> Result<(), String> {
    if !has_tauri() {
        return Ok(());
    }
    let _: serde_json::Value = invoke_empty("cache_library_open_dir").await?;
    Ok(())
}

#[allow(dead_code)]
pub async fn cache_library_promote_existing() -> Result<usize, String> {
    if !has_tauri() {
        return Ok(0);
    }
    invoke_empty("cache_library_promote_existing").await
}

/* ---- Application Update Commands ---- */

pub async fn update_get_version() -> Result<String, String> {
    if !has_tauri() {
        return Ok(env!("CARGO_PKG_VERSION").to_string());
    }
    invoke_empty("update_get_version").await
}

pub async fn update_check() -> Result<UpdateInfo, String> {
    if !has_tauri() {
        let cur = env!("CARGO_PKG_VERSION").to_string();
        return Ok(UpdateInfo {
            current_version: cur.clone(),
            latest_version: cur,
            has_update: false,
            release_name: String::new(),
            release_notes: "浏览器预览模式".to_string(),
            published_at: String::new(),
            html_url: "https://github.com/Genlue/Aria/releases".to_string(),
            asset_name: None,
            download_url: None,
            asset_size: 0,
        });
    }
    invoke_empty("update_check").await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DownloadUpdateArgs<'a> {
    download_url: &'a str,
    asset_name: Option<&'a str>,
}

pub async fn update_download_and_install(
    download_url: &str,
    asset_name: Option<&str>,
) -> Result<String, String> {
    invoke(
        "update_download_and_install",
        &DownloadUpdateArgs {
            download_url,
            asset_name,
        },
    )
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OptUrlArgs<'a> {
    url: Option<&'a str>,
}

pub async fn update_open_url(url: Option<&str>) -> Result<(), String> {
    if !has_tauri() {
        return Ok(());
    }
    let _: serde_json::Value = invoke("update_open_url", &OptUrlArgs { url }).await?;
    Ok(())
}

/* ---- Library & Settings Commands ---- */

pub async fn library_load() -> Result<LibraryState, String> {
    if !has_tauri() {
        return Ok(LibraryState::default());
    }
    invoke_empty("library_load").await
}

pub async fn library_toggle_favorite(track: &Track) -> Result<bool, String> {
    if !has_tauri() {
        return Ok(true);
    }
    invoke("library_toggle_favorite", &TrackOnlyArgs { track }).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CreatePlaylistArgs<'a> {
    name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cover_url: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pinned: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tracks: Option<&'a [Track]>,
}

#[allow(dead_code)]
pub async fn library_create_playlist(name: &str) -> Result<UserPlaylist, String> {
    library_create_playlist_with_meta(name, None, None, false, None).await
}

pub async fn library_create_playlist_with_meta(
    name: &str,
    description: Option<&str>,
    cover_url: Option<&str>,
    pinned: bool,
    tracks: Option<&[Track]>,
) -> Result<UserPlaylist, String> {
    invoke(
        "library_create_playlist",
        &CreatePlaylistArgs {
            name,
            description,
            cover_url,
            pinned: Some(pinned),
            tracks,
        },
    )
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RenamePlaylistArgs<'a> {
    playlist_id: &'a str,
    new_name: &'a str,
}

#[allow(dead_code)]
pub async fn library_rename_playlist(
    playlist_id: &str,
    new_name: &str,
) -> Result<UserPlaylist, String> {
    invoke(
        "library_rename_playlist",
        &RenamePlaylistArgs {
            playlist_id,
            new_name,
        },
    )
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UpdatePlaylistArgs<'a> {
    playlist_id: &'a str,
    name: &'a str,
    description: Option<&'a str>,
    cover_url: Option<&'a str>,
    pinned: Option<bool>,
}

pub async fn library_update_playlist(
    playlist_id: &str,
    name: &str,
    description: Option<&str>,
    cover_url: Option<&str>,
    pinned: Option<bool>,
) -> Result<UserPlaylist, String> {
    invoke(
        "library_update_playlist",
        &UpdatePlaylistArgs {
            playlist_id,
            name,
            description,
            cover_url,
            pinned,
        },
    )
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DuplicatePlaylistArgs<'a> {
    playlist_id: &'a str,
    new_name: Option<&'a str>,
}

pub async fn library_duplicate_playlist(
    playlist_id: &str,
    new_name: Option<&str>,
) -> Result<UserPlaylist, String> {
    invoke(
        "library_duplicate_playlist",
        &DuplicatePlaylistArgs {
            playlist_id,
            new_name,
        },
    )
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ReorderPlaylistsArgs<'a> {
    ordered_ids: &'a [String],
}

pub async fn library_reorder_playlists(ordered_ids: &[String]) -> Result<Vec<UserPlaylist>, String> {
    invoke(
        "library_reorder_playlists",
        &ReorderPlaylistsArgs { ordered_ids },
    )
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PlaylistIdArgs<'a> {
    playlist_id: &'a str,
}

pub async fn library_delete_playlist(playlist_id: &str) -> Result<bool, String> {
    invoke("library_delete_playlist", &PlaylistIdArgs { playlist_id }).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AddToPlaylistArgs<'a> {
    playlist_id: &'a str,
    track: &'a Track,
}

pub async fn library_add_to_playlist(
    playlist_id: &str,
    track: &Track,
) -> Result<UserPlaylist, String> {
    invoke(
        "library_add_to_playlist",
        &AddToPlaylistArgs { playlist_id, track },
    )
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AddTracksToPlaylistArgs<'a> {
    playlist_id: &'a str,
    tracks: &'a [Track],
}

pub async fn library_add_tracks_to_playlist(
    playlist_id: &str,
    tracks: &[Track],
) -> Result<UserPlaylist, String> {
    invoke(
        "library_add_tracks_to_playlist",
        &AddTracksToPlaylistArgs {
            playlist_id,
            tracks,
        },
    )
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RemoveFromPlaylistArgs<'a> {
    playlist_id: &'a str,
    track_id: &'a str,
    source: Option<&'a str>,
}

pub async fn library_remove_from_playlist(
    playlist_id: &str,
    track_id: &str,
    source: &str,
) -> Result<UserPlaylist, String> {
    invoke(
        "library_remove_from_playlist",
        &RemoveFromPlaylistArgs {
            playlist_id,
            track_id,
            source: Some(source),
        },
    )
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RemoveTracksFromPlaylistArgs<'a> {
    playlist_id: &'a str,
    keys: &'a [String],
}

pub async fn library_remove_tracks_from_playlist(
    playlist_id: &str,
    keys: &[String],
) -> Result<UserPlaylist, String> {
    invoke(
        "library_remove_tracks_from_playlist",
        &RemoveTracksFromPlaylistArgs { playlist_id, keys },
    )
    .await
}

pub async fn library_clear_playlist(playlist_id: &str) -> Result<UserPlaylist, String> {
    invoke("library_clear_playlist", &PlaylistIdArgs { playlist_id }).await
}

pub async fn library_dedup_playlist(playlist_id: &str) -> Result<UserPlaylist, String> {
    invoke("library_dedup_playlist", &PlaylistIdArgs { playlist_id }).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SortPlaylistArgs<'a> {
    playlist_id: &'a str,
    sort_by: &'a str,
    descending: bool,
}

pub async fn library_sort_playlist(
    playlist_id: &str,
    sort_by: &str,
    descending: bool,
) -> Result<UserPlaylist, String> {
    invoke(
        "library_sort_playlist",
        &SortPlaylistArgs {
            playlist_id,
            sort_by,
            descending,
        },
    )
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MovePlaylistTrackArgs<'a> {
    playlist_id: &'a str,
    track_key: &'a str,
    direction: &'a str,
}

pub async fn library_move_playlist_track(
    playlist_id: &str,
    track_key: &str,
    direction: &str,
) -> Result<UserPlaylist, String> {
    invoke(
        "library_move_playlist_track",
        &MovePlaylistTrackArgs {
            playlist_id,
            track_key,
            direction,
        },
    )
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ReplaceTrackArgs<'a> {
    old_id: &'a str,
    old_source: &'a str,
    new_track: &'a Track,
}

pub async fn library_replace_track(
    old_id: &str,
    old_source: &str,
    new_track: &Track,
) -> Result<LibraryState, String> {
    if !has_tauri() {
        return Ok(LibraryState::default());
    }
    invoke(
        "library_replace_track",
        &ReplaceTrackArgs {
            old_id,
            old_source,
            new_track,
        },
    )
    .await
}

pub async fn library_record_history(track: &Track) -> Result<(), String> {
    if !has_tauri() {
        return Ok(());
    }
    invoke("library_record_history", &TrackOnlyArgs { track }).await
}

pub async fn library_clear_history() -> Result<(), String> {
    if !has_tauri() {
        return Ok(());
    }
    let _: serde_json::Value = invoke_empty("library_clear_history").await?;
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SettingsArgs<'a> {
    settings: &'a AppSettings,
}

pub async fn settings_save(settings: &AppSettings) -> Result<AppSettings, String> {
    if !has_tauri() {
        return Ok(settings.clone());
    }
    invoke("settings_save", &SettingsArgs { settings }).await
}

/* ---- Local Music & Downloads ---- */

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FolderArgs<'a> {
    folder: &'a str,
}

pub async fn local_scan_folder(folder: &str) -> Result<Vec<Track>, String> {
    invoke("local_scan_folder", &FolderArgs { folder }).await
}

pub async fn local_remove_folder(folder: &str) -> Result<AppSettings, String> {
    invoke("local_remove_folder", &FolderArgs { folder }).await
}

pub async fn local_list_tracks() -> Result<Vec<Track>, String> {
    if !has_tauri() {
        return Ok(Vec::new());
    }
    invoke_empty("local_list_tracks").await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DownloadArgs<'a> {
    track: &'a Track,
    quality: Option<&'a str>,
    stream_url: Option<&'a str>,
    headers: Option<&'a HashMap<String, String>>,
}

pub async fn track_download(
    track: &Track,
    quality: Option<&str>,
    stream_url: Option<&str>,
) -> Result<DownloadRecord, String> {
    invoke(
        "track_download",
        &DownloadArgs {
            track,
            quality,
            stream_url,
            headers: None,
        },
    )
    .await
}

pub async fn downloads_list() -> Result<Vec<DownloadRecord>, String> {
    if !has_tauri() {
        return Ok(Vec::new());
    }
    invoke_empty("downloads_list").await
}

/* ---- Play Statistics ---- */

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StatsRecordArgs<'a> {
    track: &'a Track,
    played_ms: Option<u64>,
}

pub async fn stats_record_play(track: &Track, played_ms: u64) -> Result<TrackPlayStat, String> {
    invoke(
        "stats_record_play",
        &StatsRecordArgs {
            track,
            played_ms: Some(played_ms),
        },
    )
    .await
}

pub async fn stats_list() -> Result<Vec<TrackPlayStat>, String> {
    if !has_tauri() {
        return Ok(Vec::new());
    }
    invoke_empty("stats_list").await
}

pub async fn stats_clear() -> Result<(), String> {
    if !has_tauri() {
        return Ok(());
    }
    let _: serde_json::Value = invoke_empty("stats_clear").await?;
    Ok(())
}

/* ---- LX Custom Sources ---- */

pub async fn lx_sources_list() -> Result<Vec<LxSourceMeta>, String> {
    if !has_tauri() {
        return Ok(Vec::new());
    }
    invoke_empty("lx_sources_list").await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LxImportTextArgs<'a> {
    script_text: &'a str,
    origin_url: Option<&'a str>,
}

pub async fn lx_source_import_text(
    script_text: &str,
    origin_url: Option<&str>,
) -> Result<LxSourceMeta, String> {
    invoke(
        "lx_source_import_text",
        &LxImportTextArgs {
            script_text,
            origin_url,
        },
    )
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UrlArgs<'a> {
    url: &'a str,
}

pub async fn lx_source_import_url(url: &str) -> Result<LxSourceMeta, String> {
    invoke("lx_source_import_url", &UrlArgs { url }).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct IdArgs<'a> {
    id: &'a str,
}

pub async fn lx_source_remove(id: &str) -> Result<bool, String> {
    invoke("lx_source_remove", &IdArgs { id }).await
}

#[allow(dead_code)]
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OptIdArgs<'a> {
    id: Option<&'a str>,
}

#[allow(dead_code)]
pub async fn lx_source_set_active(id: Option<&str>) -> Result<Option<String>, String> {
    if !has_tauri() {
        return Ok(id.map(|s| s.to_string()));
    }
    invoke("lx_source_set_active", &OptIdArgs { id }).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct IdsArgs<'a> {
    ids: &'a [String],
}

pub async fn lx_sources_set_active_list(ids: &[String]) -> Result<Vec<String>, String> {
    if !has_tauri() {
        return Ok(ids.to_vec());
    }
    invoke("lx_sources_set_active_list", &IdsArgs { ids }).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OrderedIdsArgs<'a> {
    ordered_ids: &'a [String],
}

pub async fn lx_sources_reorder(ordered_ids: &[String]) -> Result<Vec<LxSourceMeta>, String> {
    if !has_tauri() {
        return Ok(Vec::new());
    }
    invoke("lx_sources_reorder", &OrderedIdsArgs { ordered_ids }).await
}

pub async fn lx_source_set_primary(id: &str) -> Result<Vec<LxSourceMeta>, String> {
    if !has_tauri() {
        return Ok(Vec::new());
    }
    invoke("lx_source_set_primary", &IdArgs { id }).await
}

pub async fn lx_source_get_script(id: &str) -> Result<String, String> {
    invoke("lx_source_get_script", &IdArgs { id }).await
}

/* ---- Backup, Import/Export & WebDAV Sync ---- */

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BackupExportJsonArgs<'a> {
    scopes: &'a BackupScopeSelection,
    include_credentials: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BackupExportFileArgs<'a> {
    path: &'a str,
    scopes: &'a BackupScopeSelection,
    include_credentials: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BackupJsonArgs<'a> {
    json_text: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BackupPathArgs<'a> {
    path: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BackupImportJsonArgs<'a> {
    json_text: &'a str,
    scopes: &'a BackupScopeSelection,
    mode: BackupImportMode,
    preserve_credentials: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BackupImportFileArgs<'a> {
    path: &'a str,
    scopes: &'a BackupScopeSelection,
    mode: BackupImportMode,
    preserve_credentials: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WebDavConfigArgs<'a> {
    config: &'a WebDavConfig,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WebDavUploadArgs<'a> {
    config: &'a WebDavConfig,
    scopes: &'a BackupScopeSelection,
    include_credentials: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WebDavDownloadArgs<'a> {
    config: &'a WebDavConfig,
    scopes: &'a BackupScopeSelection,
    mode: BackupImportMode,
    preserve_credentials: bool,
}

pub async fn backup_default_export_path() -> Result<String, String> {
    if !has_tauri() {
        return Ok("aria-backup.json".to_string());
    }
    invoke_empty("backup_default_export_path").await
}

pub async fn backup_export_json(
    scopes: &BackupScopeSelection,
    include_credentials: bool,
) -> Result<String, String> {
    invoke(
        "backup_export_json",
        &BackupExportJsonArgs {
            scopes,
            include_credentials,
        },
    )
    .await
}

pub async fn backup_export_to_file(
    path: &str,
    scopes: &BackupScopeSelection,
    include_credentials: bool,
) -> Result<BackupInspectResult, String> {
    invoke(
        "backup_export_to_file",
        &BackupExportFileArgs {
            path,
            scopes,
            include_credentials,
        },
    )
    .await
}

pub async fn backup_inspect_json(json_text: &str) -> Result<BackupInspectResult, String> {
    invoke("backup_inspect_json", &BackupJsonArgs { json_text }).await
}

pub async fn backup_inspect_file(path: &str) -> Result<BackupInspectResult, String> {
    invoke("backup_inspect_file", &BackupPathArgs { path }).await
}

pub async fn backup_import_json(
    json_text: &str,
    scopes: &BackupScopeSelection,
    mode: BackupImportMode,
    preserve_credentials: bool,
) -> Result<BackupApplySummary, String> {
    invoke(
        "backup_import_json",
        &BackupImportJsonArgs {
            json_text,
            scopes,
            mode,
            preserve_credentials,
        },
    )
    .await
}

pub async fn backup_import_file(
    path: &str,
    scopes: &BackupScopeSelection,
    mode: BackupImportMode,
    preserve_credentials: bool,
) -> Result<BackupApplySummary, String> {
    invoke(
        "backup_import_file",
        &BackupImportFileArgs {
            path,
            scopes,
            mode,
            preserve_credentials,
        },
    )
    .await
}

pub async fn webdav_test(config: &WebDavConfig) -> Result<WebDavTestResult, String> {
    invoke("webdav_test", &WebDavConfigArgs { config }).await
}

pub async fn webdav_upload(
    config: &WebDavConfig,
    scopes: &BackupScopeSelection,
    include_credentials: bool,
) -> Result<WebDavUploadResult, String> {
    invoke(
        "webdav_upload",
        &WebDavUploadArgs {
            config,
            scopes,
            include_credentials,
        },
    )
    .await
}

pub async fn webdav_inspect(config: &WebDavConfig) -> Result<BackupInspectResult, String> {
    invoke("webdav_inspect", &WebDavConfigArgs { config }).await
}

pub async fn webdav_download(
    config: &WebDavConfig,
    scopes: &BackupScopeSelection,
    mode: BackupImportMode,
    preserve_credentials: bool,
) -> Result<WebDavDownloadResult, String> {
    invoke(
        "webdav_download",
        &WebDavDownloadArgs {
            config,
            scopes,
            mode,
            preserve_credentials,
        },
    )
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PlayerReportStatusArgs<'a> {
    status: &'a PlayerRuntimeStatus,
}

pub async fn player_report_status(status: &PlayerRuntimeStatus) -> Result<(), String> {
    if !has_tauri() {
        return Ok(());
    }
    let _: serde_json::Value = invoke(
        "player_report_status",
        &PlayerReportStatusArgs { status },
    )
    .await?;
    Ok(())
}

pub fn listen_tauri_event<F>(event_name: &str, on_payload: F)
where
    F: Fn(JsValue) + 'static,
{
    let Some(win) = global_window() else {
        return;
    };
    let Ok(tauri) = Reflect::get(&win, &JsValue::from_str("__TAURI__")) else {
        return;
    };
    if tauri.is_undefined() || tauri.is_null() {
        return;
    }
    let Ok(event_ns) = Reflect::get(&tauri, &JsValue::from_str("event")) else {
        return;
    };
    let Ok(listen_val) = Reflect::get(&event_ns, &JsValue::from_str("listen")) else {
        return;
    };
    let Ok(listen_fn) = listen_val.dyn_into::<Function>() else {
        return;
    };
    let cb = Closure::<dyn FnMut(JsValue)>::new(move |ev: JsValue| {
        let payload = Reflect::get(&ev, &JsValue::from_str("payload")).unwrap_or(JsValue::NULL);
        on_payload(payload);
    });
    let _ = listen_fn.call2(&event_ns, &JsValue::from_str(event_name), cb.as_ref());
    cb.forget();
}

pub fn trigger_json_download(filename: &str, json_text: &str) -> Result<(), String> {
    let win = global_window().ok_or_else(|| "浏览器窗口不可用".to_string())?;
    let doc = win.document().ok_or_else(|| "文档对象不可用".to_string())?;
    let parts = Array::new();
    parts.push(&JsValue::from_str(json_text));
    let bag = web_sys::BlobPropertyBag::new();
    bag.set_type("application/json;charset=utf-8");
    let blob = web_sys::Blob::new_with_str_sequence_and_options(&parts, &bag)
        .map_err(js_err_to_string)?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(js_err_to_string)?;
    let el = doc.create_element("a").map_err(js_err_to_string)?;
    let anchor: web_sys::HtmlAnchorElement = el
        .dyn_into()
        .map_err(|_| "无法创建下载链接元素".to_string())?;
    anchor.set_href(&url);
    anchor.set_download(filename);
    if let Some(body) = doc.body() {
        let _ = body.append_child(&anchor);
        anchor.click();
        let _ = body.remove_child(&anchor);
    } else {
        anchor.click();
    }
    let _ = web_sys::Url::revoke_object_url(&url);
    Ok(())
}

/* ---- window.AriaAudio Bridge ---- */

fn audio_obj() -> Option<JsValue> {
    let win = global_window()?;
    let val = Reflect::get(&win, &JsValue::from_str("AriaAudio")).ok()?;
    if val.is_undefined() || val.is_null() {
        None
    } else {
        Some(val)
    }
}

fn call_audio_method(method: &str, args: &[JsValue]) -> Result<JsValue, String> {
    let obj = audio_obj().ok_or_else(|| "AriaAudio unavailable".to_string())?;
    let func_val = Reflect::get(&obj, &JsValue::from_str(method)).map_err(js_err_to_string)?;
    let func: Function = func_val.dyn_into().map_err(js_err_to_string)?;
    let arr = Array::new();
    for a in args {
        arr.push(a);
    }
    func.apply(&obj, &arr).map_err(js_err_to_string)
}

#[derive(Serialize)]
struct AudioMetadata<'a> {
    title: &'a str,
    artist: &'a str,
    album: &'a str,
    cover: &'a str,
}

pub async fn audio_load_and_play(url: &str, track: &Track) -> Result<(), String> {
    let meta = AudioMetadata {
        title: &track.name,
        artist: &track.artist,
        album: &track.album,
        cover: track.cover_url.as_deref().unwrap_or(""),
    };
    let meta_js = to_js_value(&meta)?;
    let res = call_audio_method("loadAndPlay", &[JsValue::from_str(url), meta_js])?;
    if let Ok(p) = res.dyn_into::<Promise>() {
        JsFuture::from(p).await.map_err(js_err_to_string)?;
    }
    Ok(())
}

pub async fn audio_play() -> Result<(), String> {
    let res = call_audio_method("play", &[])?;
    if let Ok(p) = res.dyn_into::<Promise>() {
        JsFuture::from(p).await.map_err(js_err_to_string)?;
    }
    Ok(())
}

pub fn audio_pause() {
    let _ = call_audio_method("pause", &[]);
}

pub fn audio_stop() {
    let _ = call_audio_method("stop", &[]);
}

pub fn audio_seek(ms: u64) {
    let _ = call_audio_method("seek", &[JsValue::from_f64(ms as f64)]);
}

pub fn audio_set_volume(vol: f64) {
    let _ = call_audio_method("setVolume", &[JsValue::from_f64(vol)]);
}

pub fn audio_set_muted(muted: bool) {
    let _ = call_audio_method("setMuted", &[JsValue::from_bool(muted)]);
}

pub fn audio_set_eq_bands(bands: &[f64; 10]) {
    let arr = Array::new();
    for &b in bands {
        arr.push(&JsValue::from_f64(b));
    }
    let _ = call_audio_method("setEqBands", &[arr.into()]);
}

pub fn audio_set_eq_preset(name: &str) -> [f64; 10] {
    let mut out = [0.0; 10];
    if let Ok(val) = call_audio_method("setEqPreset", &[JsValue::from_str(name)]) {
        if let Some(arr) = val.dyn_ref::<Array>() {
            for (i, slot) in out.iter_mut().enumerate() {
                if let Some(v) = arr.get(i as u32).as_f64() {
                    *slot = v;
                }
            }
        }
    }
    out
}

pub fn audio_get_spectrum(bar_count: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; bar_count];
    if let Ok(val) = call_audio_method("getSpectrum", &[JsValue::from_f64(bar_count as f64)]) {
        if let Some(arr) = val.dyn_ref::<Array>() {
            let len = (arr.length() as usize).min(bar_count);
            for (i, slot) in out.iter_mut().take(len).enumerate() {
                *slot = arr.get(i as u32).as_f64().unwrap_or(0.0) as f32;
            }
        }
    }
    out
}

pub struct AudioCallbacks {
    pub on_time_update: Box<dyn FnMut(u64, u64)>,
    pub on_ended: Box<dyn FnMut()>,
    pub on_playing: Box<dyn FnMut()>,
    pub on_pause: Box<dyn FnMut()>,
    pub on_loading: Box<dyn FnMut()>,
    pub on_error: Box<dyn FnMut(String)>,
    pub on_media_action: Box<dyn FnMut(String, u64)>,
}

pub fn audio_subscribe(mut cbs: AudioCallbacks) {
    let Some(obj) = audio_obj() else { return };
    let Ok(sub_val) = Reflect::get(&obj, &JsValue::from_str("subscribe")) else {
        return;
    };
    let Ok(sub_fn) = sub_val.dyn_into::<Function>() else {
        return;
    };

    let map = Object::new();

    let cb_time = Closure::<dyn FnMut(f64, f64)>::new(move |cur: f64, dur: f64| {
        (cbs.on_time_update)(cur.max(0.0) as u64, dur.max(0.0) as u64);
    });
    let cb_ended = Closure::<dyn FnMut()>::new(move || (cbs.on_ended)());
    let cb_playing = Closure::<dyn FnMut()>::new(move || (cbs.on_playing)());
    let cb_pause = Closure::<dyn FnMut()>::new(move || (cbs.on_pause)());
    let cb_loading = Closure::<dyn FnMut()>::new(move || (cbs.on_loading)());
    let cb_error = Closure::<dyn FnMut(String)>::new(move |msg: String| (cbs.on_error)(msg));
    let cb_media = Closure::<dyn FnMut(String, f64)>::new(move |act: String, ms: f64| {
        (cbs.on_media_action)(act, ms.max(0.0) as u64);
    });

    let _ = Reflect::set(&map, &JsValue::from_str("onTimeUpdate"), cb_time.as_ref());
    let _ = Reflect::set(&map, &JsValue::from_str("onEnded"), cb_ended.as_ref());
    let _ = Reflect::set(&map, &JsValue::from_str("onPlaying"), cb_playing.as_ref());
    let _ = Reflect::set(&map, &JsValue::from_str("onPause"), cb_pause.as_ref());
    let _ = Reflect::set(&map, &JsValue::from_str("onLoading"), cb_loading.as_ref());
    let _ = Reflect::set(&map, &JsValue::from_str("onError"), cb_error.as_ref());
    let _ = Reflect::set(&map, &JsValue::from_str("onMediaAction"), cb_media.as_ref());

    let _ = sub_fn.call1(&obj, &map);

    cb_time.forget();
    cb_ended.forget();
    cb_playing.forget();
    cb_pause.forget();
    cb_loading.forget();
    cb_error.forget();
    cb_media.forget();
}

/* ---- window.AriaLxRuntime Bridge ---- */

fn lx_obj() -> Option<JsValue> {
    let win = global_window()?;
    let val = Reflect::get(&win, &JsValue::from_str("AriaLxRuntime")).ok()?;
    if val.is_undefined() || val.is_null() {
        None
    } else {
        Some(val)
    }
}

#[allow(dead_code)]
pub async fn lx_runtime_load_script(id: &str, script_text: &str) -> Result<LxInitResult, String> {
    let obj = lx_obj().ok_or_else(|| "AriaLxRuntime unavailable".to_string())?;
    let fn_val = Reflect::get(&obj, &JsValue::from_str("loadScript")).map_err(js_err_to_string)?;
    let func: Function = fn_val.dyn_into().map_err(js_err_to_string)?;
    let res = func
        .call2(&obj, &JsValue::from_str(id), &JsValue::from_str(script_text))
        .map_err(js_err_to_string)?;
    let promise: Promise = res.dyn_into().map_err(js_err_to_string)?;
    let out = JsFuture::from(promise).await.map_err(js_err_to_string)?;
    serde_wasm_bindgen::from_value(out).map_err(|e| e.to_string())
}

pub async fn lx_runtime_load_source(id: &str, script_text: &str) -> Result<LxInitResult, String> {
    let obj = lx_obj().ok_or_else(|| "AriaLxRuntime unavailable".to_string())?;
    let fn_val = Reflect::get(&obj, &JsValue::from_str("loadSource")).map_err(js_err_to_string)?;
    let func: Function = fn_val.dyn_into().map_err(js_err_to_string)?;
    let res = func
        .call2(&obj, &JsValue::from_str(id), &JsValue::from_str(script_text))
        .map_err(js_err_to_string)?;
    let promise: Promise = res.dyn_into().map_err(js_err_to_string)?;
    let out = JsFuture::from(promise).await.map_err(js_err_to_string)?;
    serde_wasm_bindgen::from_value(out).map_err(|e| e.to_string())
}

pub fn lx_runtime_unload_source(id: &str) {
    if let Some(obj) = lx_obj() {
        if let Ok(fn_val) = Reflect::get(&obj, &JsValue::from_str("unloadSource")) {
            if let Ok(func) = fn_val.dyn_into::<Function>() {
                let _ = func.call1(&obj, &JsValue::from_str(id));
            }
        }
    }
}

#[allow(dead_code)]
pub fn lx_runtime_unload() {
    if let Some(obj) = lx_obj() {
        if let Ok(fn_val) = Reflect::get(&obj, &JsValue::from_str("unload")) {
            if let Ok(func) = fn_val.dyn_into::<Function>() {
                let _ = func.call0(&obj);
            }
        }
    }
}

#[allow(dead_code)]
pub async fn lx_runtime_request_music_url(
    source: &str,
    track: &Track,
    quality: &str,
) -> Result<LxResolvedUrl, String> {
    lx_runtime_request_music_url_with(None, source, track, quality).await
}

pub async fn lx_runtime_request_music_url_with(
    source_id: Option<&str>,
    source: &str,
    track: &Track,
    quality: &str,
) -> Result<LxResolvedUrl, String> {
    let obj = lx_obj().ok_or_else(|| "AriaLxRuntime unavailable".to_string())?;
    let fn_val =
        Reflect::get(&obj, &JsValue::from_str("requestMusicUrl")).map_err(js_err_to_string)?;
    let func: Function = fn_val.dyn_into().map_err(js_err_to_string)?;
    let track_js = to_js_value(track)?;
    let args = Array::new();
    args.push(&JsValue::from_str(source));
    args.push(&track_js);
    args.push(&JsValue::from_str(quality));
    match source_id {
        Some(sid) => args.push(&JsValue::from_str(sid)),
        None => args.push(&JsValue::NULL),
    };
    let res = func.apply(&obj, &args).map_err(js_err_to_string)?;
    let promise: Promise = res.dyn_into().map_err(js_err_to_string)?;
    let out = JsFuture::from(promise).await.map_err(js_err_to_string)?;
    if let Some(s) = out.as_string() {
        return Ok(LxResolvedUrl {
            url: s,
            quality: quality.to_string(),
        });
    }
    let resolved: LxResolvedUrl = serde_wasm_bindgen::from_value(out)
        .map_err(|_| "LX runtime returned invalid musicUrl payload".to_string())?;
    if resolved.url.trim().is_empty() {
        return Err("LX runtime returned empty URL".to_string());
    }
    Ok(LxResolvedUrl {
        url: resolved.url,
        quality: if resolved.quality.trim().is_empty() {
            quality.to_string()
        } else {
            resolved.quality
        },
    })
}

#[allow(dead_code)]
pub async fn lx_runtime_request_lyric(source: &str, track: &Track) -> Result<LyricData, String> {
    lx_runtime_request_lyric_with(None, source, track).await
}

pub async fn lx_runtime_request_lyric_with(
    source_id: Option<&str>,
    source: &str,
    track: &Track,
) -> Result<LyricData, String> {
    let obj = lx_obj().ok_or_else(|| "AriaLxRuntime unavailable".to_string())?;
    let fn_val =
        Reflect::get(&obj, &JsValue::from_str("requestLyric")).map_err(js_err_to_string)?;
    let func: Function = fn_val.dyn_into().map_err(js_err_to_string)?;
    let track_js = to_js_value(track)?;
    let args = Array::new();
    args.push(&JsValue::from_str(source));
    args.push(&track_js);
    match source_id {
        Some(sid) => args.push(&JsValue::from_str(sid)),
        None => args.push(&JsValue::NULL),
    };
    let res = func.apply(&obj, &args).map_err(js_err_to_string)?;
    let promise: Promise = res.dyn_into().map_err(js_err_to_string)?;
    let out = JsFuture::from(promise).await.map_err(js_err_to_string)?;
    serde_wasm_bindgen::from_value(out).map_err(|e| e.to_string())
}

/* ---- Browser Preview Demo Data (when window.__TAURI__ is absent) ---- */

fn demo_tracks() -> Vec<Track> {
    vec![
        Track {
            id: "demo-1".to_string(),
            source: "wy".to_string(),
            name: "Liquid Glass Overture".to_string(),
            artist: "Aria Ensemble".to_string(),
            album: "Golden Gate Sessions".to_string(),
            duration_ms: 214_000,
            cover_url: None,
            qualities: vec!["128k".into(), "320k".into(), "flac".into()],
            extra: serde_json::Value::Null,
        },
        Track {
            id: "demo-2".to_string(),
            source: "kw".to_string(),
            name: "夜曲 Nocturne".to_string(),
            artist: "林间风".to_string(),
            album: "Midnight Resonance".to_string(),
            duration_ms: 238_000,
            cover_url: None,
            qualities: vec!["128k".into(), "320k".into()],
            extra: serde_json::Value::Null,
        },
        Track {
            id: "demo-3".to_string(),
            source: "kg".to_string(),
            name: "晴天之夏".to_string(),
            artist: "Echo Horizon".to_string(),
            album: "Coastal Breeze".to_string(),
            duration_ms: 196_000,
            cover_url: None,
            qualities: vec!["128k".into(), "320k".into(), "flac".into()],
            extra: serde_json::Value::Null,
        },
        Track {
            id: "demo-4".to_string(),
            source: "tx".to_string(),
            name: "Starlight Refraction".to_string(),
            artist: "Lumina Studio".to_string(),
            album: "Prism".to_string(),
            duration_ms: 261_000,
            cover_url: None,
            qualities: vec!["128k".into(), "320k".into()],
            extra: serde_json::Value::Null,
        },
    ]
}

fn demo_charts(source: &str) -> Vec<ChartInfo> {
    vec![
        ChartInfo {
            id: "hot".into(),
            source: source.into(),
            name: "热歌榜".into(),
            description: "当前热度最高单曲".into(),
            cover_url: None,
            update_freq: "每日更新".into(),
        },
        ChartInfo {
            id: "new".into(),
            source: source.into(),
            name: "新歌榜".into(),
            description: "最新发行精选".into(),
            cover_url: None,
            update_freq: "每日更新".into(),
        },
        ChartInfo {
            id: "soar".into(),
            source: source.into(),
            name: "飙升榜".into(),
            description: "播放量飙升曲目".into(),
            cover_url: None,
            update_freq: "每日更新".into(),
        },
    ]
}

fn demo_playlists(source: &str) -> Vec<PlaylistSummary> {
    vec![
        PlaylistSummary {
            id: "pl-1".into(),
            source: source.into(),
            name: "深夜编码 · Lo-Fi & Synthwave".into(),
            creator: "Aria Picks".into(),
            cover_url: None,
            play_count: 540_000,
            track_count: 32,
        },
        PlaylistSummary {
            id: "pl-2".into(),
            source: source.into(),
            name: "华语流行精选集".into(),
            creator: "Aria Picks".into(),
            cover_url: None,
            play_count: 920_000,
            track_count: 45,
        },
        PlaylistSummary {
            id: "pl-3".into(),
            source: source.into(),
            name: "无损 Hi-Fi 试听室".into(),
            creator: "Audiophile".into(),
            cover_url: None,
            play_count: 310_000,
            track_count: 24,
        },
    ]
}
