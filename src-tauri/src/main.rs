#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

pub use aria_core::{
    audio_proxy, backup, cache, http_utils, ipc, local_music, models, sources, storage,
};
pub use aria_tauri_lib::{audio_watch, updater};
mod commands;

use std::fs::{File, OpenOptions, TryLockError};
use std::path::Path;
use std::sync::{Arc, RwLock};
use std::time::Duration;
use tauri::{Emitter, Manager};

use crate::audio_proxy::AudioProxy;
use crate::cache::CacheManager;
use crate::commands::AppState;
use crate::ipc::{EventEmitter, IpcServer};
use crate::models::PlayerRuntimeStatus;
use crate::sources::MusicEngine;
use crate::storage::Storage;

struct SingleInstanceGuard {
    _file: File,
}

fn acquire_single_instance_lock(base_dir: &Path) -> Option<SingleInstanceGuard> {
    let _ = std::fs::create_dir_all(base_dir);
    let lock_path = base_dir.join("aria.instance.lock");
    let Ok(file) = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .open(&lock_path)
    else {
        // If lock file cannot be opened for unexpected permission reasons, don't block startup.
        return Some(SingleInstanceGuard {
            _file: OpenOptions::new()
                .create(true)
                .write(true)
                .open(std::env::temp_dir().join("aria.instance.lock"))
                .ok()?,
        });
    };

    match file.try_lock() {
        Ok(()) => Some(SingleInstanceGuard { _file: file }),
        Err(TryLockError::WouldBlock) => None,
        Err(_) => Some(SingleInstanceGuard { _file: file }),
    }
}

fn notify_existing_instance_focus(base_dir: &Path) {
    let _ = tauri::async_runtime::block_on(async move {
        for _ in 0..8 {
            if let Some(client) = ipc::connect_if_running(base_dir).await {
                let _ = client.call("window.focus", serde_json::json!({})).await;
                return;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    });
}

fn main() {
    let base_dir = Storage::default_base_dir();
    let Some(_instance_guard) = acquire_single_instance_lock(&base_dir) else {
        notify_existing_instance_focus(&base_dir);
        return;
    };

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            glass_design_host::capture_backdrop,
            commands::window_minimize,
            commands::window_toggle_maximize,
            commands::window_close,
            commands::window_start_dragging,
            commands::music_search,
            commands::music_get_charts,
            commands::music_get_chart_tracks,
            commands::music_get_hot_playlists,
            commands::music_get_playlist_tracks,
            commands::music_find_fallback_candidates,
            commands::music_get_url,
            commands::music_get_lyric,
            commands::audio_proxy_register,
            commands::audio_probe_url,
            commands::http_proxy_request,
            commands::lx_sources_list,
            commands::lx_source_import_text,
            commands::lx_source_import_url,
            commands::lx_source_remove,
            commands::lx_source_set_active,
            commands::lx_sources_set_active_list,
            commands::lx_sources_reorder,
            commands::lx_source_set_primary,
            commands::lx_source_get_script,
            commands::library_load,
            commands::library_toggle_favorite,
            commands::library_create_playlist,
            commands::library_rename_playlist,
            commands::library_update_playlist,
            commands::library_duplicate_playlist,
            commands::library_reorder_playlists,
            commands::library_delete_playlist,
            commands::library_add_to_playlist,
            commands::library_add_tracks_to_playlist,
            commands::library_remove_from_playlist,
            commands::library_remove_tracks_from_playlist,
            commands::library_clear_playlist,
            commands::library_dedup_playlist,
            commands::library_sort_playlist,
            commands::library_move_playlist_track,
            commands::library_replace_track,
            commands::library_record_history,
            commands::library_clear_history,
            commands::settings_save,
            commands::local_scan_folder,
            commands::local_remove_folder,
            commands::local_list_tracks,
            commands::track_download,
            commands::downloads_list,
            commands::stats_record_play,
            commands::stats_list,
            commands::stats_clear,
            commands::cache_lookup_audio,
            commands::cache_lookup_lyric,
            commands::cache_save_lyric,
            commands::cache_invalidate_track,
            commands::cache_prefetch_track,
            commands::cache_library_ensure_track,
            commands::cache_library_list_entries,
            commands::cache_library_cached_keys,
            commands::cache_library_remove_entry,
            commands::cache_library_open_dir,
            commands::cache_library_promote_existing,
            commands::cache_get_stats,
            commands::cache_list_entries,
            commands::cache_cached_keys,
            commands::cache_remove_entry,
            commands::cache_clear,
            commands::cache_open_dir,
            commands::cache_pick_location,
            commands::cache_set_location,
            commands::update_get_version,
            commands::update_check,
            commands::update_download_and_install,
            commands::update_open_url,
            commands::backup_default_export_path,
            commands::backup_export_json,
            commands::backup_export_to_file,
            commands::backup_inspect_json,
            commands::backup_inspect_file,
            commands::backup_import_json,
            commands::backup_import_file,
            commands::webdav_test,
            commands::webdav_upload,
            commands::webdav_inspect,
            commands::webdav_download,
            commands::player_report_status,
        ])
        .setup(|app| {
            glass_design_host::install(app.handle())?;

            let storage = Storage::new_default()
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
            // Honour a user-chosen cache root; fall back to the default location if the
            // custom path is gone (unplugged drive, deleted folder, ...).
            let custom_cache_root = storage.get_settings().cache_dir.trim().to_string();
            let cache = if custom_cache_root.is_empty() {
                CacheManager::new(storage.base_dir())
            } else {
                CacheManager::new(Path::new(&custom_cache_root))
            }
            .or_else(|_| CacheManager::new(storage.base_dir()))
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
            let lib_keys = storage.protected_library_track_keys();
            cache.set_protected_library_keys(lib_keys.clone());
            cache.prune_library_downloads(&lib_keys);
            let audio_proxy = tauri::async_runtime::block_on(AudioProxy::start())
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
            let music_engine = MusicEngine::new()
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
            let http_client = http_utils::build_direct_client(
                Duration::from_secs(5),
                Some(Duration::from_secs(20)),
            )
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
            let player_status = Arc::new(RwLock::new(PlayerRuntimeStatus::default()));

            let app_handle = app.handle().clone();
            let emitter: EventEmitter = Arc::new(move |event_name: &str, payload: serde_json::Value| {
                if event_name == "window-focus" {
                    if let Some(win) = app_handle.get_webview_window("main") {
                        let _ = win.unminimize();
                        let _ = win.show();
                        let _ = win.set_focus();
                    }
                }
                let _ = app_handle.emit(event_name, payload);
            });
            if let Ok(ipc_server) = tauri::async_runtime::block_on(IpcServer::start(
                storage.clone(),
                cache.clone(),
                music_engine.clone(),
                player_status.clone(),
                emitter,
            )) {
                app.manage(ipc_server);
            }

            app.manage(AppState {
                storage,
                cache,
                audio_proxy,
                music_engine,
                http_client,
                player_status,
            });

            // 监听系统默认音频输出设备变化：耳机拔掉 / 蓝牙断联时通知前端自动暂停
            audio_watch::spawn(app.handle().clone());

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Failed to build Aria");

    app.run(|app_handle, event| {
        if let tauri::RunEvent::Exit = event {
            if let Some(ipc_server) = app_handle.try_state::<IpcServer>() {
                ipc_server.cleanup();
            }
        }
    });
}
