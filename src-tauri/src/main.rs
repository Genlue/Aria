#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio_proxy;
mod commands;
mod local_music;
mod models;
mod sources;
mod storage;

#[cfg(test)]
mod tests;

use std::time::Duration;
use tauri::Manager;

use crate::audio_proxy::AudioProxy;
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
            commands::music_get_url,
            commands::music_get_lyric,
            commands::audio_proxy_register,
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
            commands::settings_save,
            commands::local_scan_folder,
            commands::local_list_tracks,
            commands::track_download,
            commands::downloads_list,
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
            let audio_proxy = tauri::async_runtime::block_on(AudioProxy::start())
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
            let music_engine = MusicEngine::new()
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
            let http_client = reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::limited(10))
                .connect_timeout(Duration::from_secs(10))
                .timeout(Duration::from_secs(20))
                .build()
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;

            app.manage(AppState {
                storage,
                audio_proxy,
                music_engine,
                http_client,
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Failed to launch Aira");
}
