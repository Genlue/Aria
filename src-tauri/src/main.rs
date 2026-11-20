#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio_proxy;
mod cache;
mod commands;
mod local_music;
mod models;
mod sources;
mod storage;
mod updater;

#[cfg(test)]
mod tests;

use std::time::Duration;
use tauri::Manager;

use crate::audio_proxy::AudioProxy;
use crate::cache::CacheManager;
use crate::commands::AppState;
use crate::sources::MusicEngine;
use crate::storage::Storage;

fn main() {
    tauri::Builder::default()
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
            commands::lx_source_get_script,
            commands::library_load,
            commands::library_toggle_favorite,
            commands::library_create_playlist,
            commands::library_delete_playlist,
            commands::library_add_to_playlist,
            commands::library_remove_from_playlist,
            commands::library_record_history,
            commands::library_clear_history,
            commands::settings_save,
            commands::local_scan_folder,
            commands::local_remove_folder,
            commands::local_list_tracks,
            commands::track_download,
            commands::downloads_list,
            commands::cache_lookup_audio,
            commands::cache_lookup_lyric,
            commands::cache_save_lyric,
            commands::cache_invalidate_track,
            commands::cache_prefetch_track,
            commands::cache_get_stats,
            commands::cache_list_entries,
            commands::cache_cached_keys,
            commands::cache_remove_entry,
            commands::cache_clear,
            commands::cache_open_dir,
            commands::update_get_version,
            commands::update_check,
            commands::update_download_and_install,
            commands::update_open_url,
        ])
        .setup(|app| {
            // Disable WDA_EXCLUDEFROMCAPTURE so the window is visible (not blacked out)
            // in remote desktop (e.g. GameViewer), screen capture, and taskbar previews.
            glass_design_host::install_with(
                app.handle(),
                glass_design_host::HostOptions {
                    exclude_from_capture: false,
                },
            )?;

            let storage = Storage::new_default()
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
            let cache = CacheManager::new(storage.base_dir())
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
            let audio_proxy = tauri::async_runtime::block_on(AudioProxy::start())
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
            let music_engine = MusicEngine::new()
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
            let http_client = reqwest::Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::limited(10))
                .connect_timeout(Duration::from_secs(10))
                .timeout(Duration::from_secs(20))
                .build()
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;

            app.manage(AppState {
                storage,
                cache,
                audio_proxy,
                music_engine,
                http_client,
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Failed to launch Aria");
}
