use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use glass_design::prelude::*;
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;

use crate::tauri_bridge::{self, AudioCallbacks};
use crate::types::{
    format_duration, parse_lrc, source_label, AppPage, AppSettings, BackupApplySummary,
    CacheStats, LxInitResult, LxSourceMeta, LyricData, PlayerRuntimeStatus, PlaylistModalRequest,
    Track, TrackPlayStat, UpdateInfo, UserPlaylist,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaySourceOverride {
    Auto,
    BuiltinOnly,
    LxSource(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavEntry {
    pub page: AppPage,
    pub playlist_id: Option<String>,
}

pub const ACCENT_PRESETS: &[(&str, &str)] = &[
    ("海蓝", "#0a84ff"),
    ("靛紫", "#5e5ce6"),
    ("品红", "#ff2d55"),
    ("琥珀", "#ff9f0a"),
    ("翠绿", "#30d158"),
    ("青碧", "#32ade6"),
    ("紫罗兰", "#af52de"),
];

pub fn normalize_accent_static(raw: &str) -> &'static str {
    let trimmed = raw.trim();
    for &(_, hex) in ACCENT_PRESETS {
        if trimmed.eq_ignore_ascii_case(hex) {
            return hex;
        }
    }
    match trimmed.to_ascii_lowercase().as_str() {
        "indigo" => "#5e5ce6",
        "blue" => "#0a84ff",
        "pink" | "rose" => "#ff2d55",
        "orange" | "amber" => "#ff9f0a",
        "green" => "#30d158",
        "teal" | "cyan" => "#32ade6",
        "purple" => "#af52de",
        _ => "#0a84ff",
    }
}

pub fn accent_label_static(raw: &str) -> &'static str {
    let canonical = normalize_accent_static(raw);
    ACCENT_PRESETS
        .iter()
        .find(|&&(_, hex)| hex.eq_ignore_ascii_case(canonical))
        .map(|&(label, _)| label)
        .unwrap_or("海蓝")
}

#[derive(Clone, Copy)]
pub struct PlayerState {
    pub active_page: RwSignal<AppPage>,
    pub nav_history: RwSignal<Vec<NavEntry>>,
    pub nav_index: RwSignal<usize>,
    pub nav_hidden: RwSignal<bool>,
    pub maximized: RwSignal<bool>,

    pub current_track: RwSignal<Option<Track>>,
    pub queue: RwSignal<Vec<Track>>,
    pub queue_index: RwSignal<Option<usize>>,
    pub play_mode: RwSignal<PlayMode>,
    pub playing: RwSignal<bool>,
    pub loading: RwSignal<bool>,
    pub current_ms: RwSignal<u64>,
    pub duration_ms: RwSignal<u64>,
    pub volume: RwSignal<f64>,
    pub muted: RwSignal<bool>,
    pub spectrum: RwSignal<Vec<f32>>,

    pub lyrics: RwSignal<Vec<LyricLine>>,
    pub active_lyric_idx: RwSignal<Option<usize>>,

    pub favorites: RwSignal<Vec<Track>>,
    pub playlists: RwSignal<Vec<UserPlaylist>>,
    pub selected_playlist_id: RwSignal<Option<String>>,
    pub playlist_modal: RwSignal<Option<PlaylistModalRequest>>,
    pub history: RwSignal<Vec<Track>>,
    pub settings: RwSignal<AppSettings>,

    /// 每首歌的累计播放次数（key = `source:id`）
    pub play_counts: RwSignal<HashMap<String, u64>>,
    /// 播放统计明细（按播放次数倒序）
    pub play_stats: RwSignal<Vec<TrackPlayStat>>,
    /// 随机播放的实际播放历史（用于「上一曲」回退到真正上一首）
    shuffle_history: RwSignal<Vec<String>>,
    /// 本次播放累计的有效收听时长（毫秒），达到阈值后计一次播放
    listen_accum_ms: RwSignal<u64>,
    /// 本次播放是否已经计入统计，避免同一首重复计数
    listen_counted: RwSignal<bool>,
    /// 上一次 timeupdate 的播放位置，用于计算真实收听增量（跳过 seek 跳跃）
    last_tick_ms: RwSignal<u64>,

    pub lx_sources: RwSignal<Vec<LxSourceMeta>>,
    pub lx_supported_sources: RwSignal<Vec<String>>,
    pub lx_active_info: RwSignal<Option<LxInitResult>>,
    pub lx_runtimes: RwSignal<HashMap<String, LxInitResult>>,

    pub eq_bands: RwSignal<[f64; 10]>,
    pub eq_preset: RwSignal<String>,

    pub queue_open: RwSignal<bool>,
    pub now_playing_open: RwSignal<bool>,
    /// 沉浸播放器抽屉拖拽进度（None = 非拖拽态；Some(0.0..=1.0) = 跟手拖拽中，0 收起 / 1 展开）
    pub now_playing_drag_p: RwSignal<Option<f64>>,
    pub now_playing_drag_vel: RwSignal<f64>,
    pub eq_open: RwSignal<bool>,
    pub playlist_picker_track: RwSignal<Option<Track>>,
    pub fallback_picker_track: RwSignal<Option<Track>>,

    pub search_query: RwSignal<String>,
    pub search_trigger: RwSignal<u64>,
    pub page_search_query: RwSignal<String>,
    pub active_quality_label: RwSignal<Option<String>>,
    pub active_source_id: RwSignal<Option<String>>,
    pub active_lx_label: RwSignal<Option<String>>,
    pub current_is_cached: RwSignal<bool>,
    pub current_cache_kind: RwSignal<Option<String>>,
    pub cached_keys: RwSignal<HashSet<String>>,
    pub library_cached_keys: RwSignal<HashSet<String>>,
    pub syncing_library_cache: RwSignal<bool>,
    pub cache_stats: RwSignal<CacheStats>,

    pub app_version: RwSignal<String>,
    pub update_info: RwSignal<Option<UpdateInfo>>,
    pub checking_update: RwSignal<bool>,
    pub installing_update: RwSignal<bool>,

    play_generation: RwSignal<u64>,
    last_prefetched_key: RwSignal<Option<String>>,
}

impl PlayerState {
    pub fn provide() -> Self {
        let state = Self {
            active_page: RwSignal::new(AppPage::Discover),
            nav_history: RwSignal::new(vec![NavEntry {
                page: AppPage::Discover,
                playlist_id: None,
            }]),
            nav_index: RwSignal::new(0),
            nav_hidden: RwSignal::new(false),
            maximized: RwSignal::new(false),

            current_track: RwSignal::new(None),
            queue: RwSignal::new(Vec::new()),
            queue_index: RwSignal::new(None),
            play_mode: RwSignal::new(PlayMode::LoopList),
            playing: RwSignal::new(false),
            loading: RwSignal::new(false),
            current_ms: RwSignal::new(0),
            duration_ms: RwSignal::new(0),
            volume: RwSignal::new(0.8),
            muted: RwSignal::new(false),
            spectrum: RwSignal::new(vec![0.06; 24]),

            lyrics: RwSignal::new(Vec::new()),
            active_lyric_idx: RwSignal::new(None),

            favorites: RwSignal::new(Vec::new()),
            playlists: RwSignal::new(Vec::new()),
            selected_playlist_id: RwSignal::new(None),
            playlist_modal: RwSignal::new(None),
            history: RwSignal::new(Vec::new()),
            settings: RwSignal::new(AppSettings::default()),

            play_counts: RwSignal::new(HashMap::new()),
            play_stats: RwSignal::new(Vec::new()),
            shuffle_history: RwSignal::new(Vec::new()),
            listen_accum_ms: RwSignal::new(0),
            listen_counted: RwSignal::new(false),
            last_tick_ms: RwSignal::new(0),

            lx_sources: RwSignal::new(Vec::new()),
            lx_supported_sources: RwSignal::new(Vec::new()),
            lx_active_info: RwSignal::new(None),
            lx_runtimes: RwSignal::new(HashMap::new()),

            eq_bands: RwSignal::new([0.0; 10]),
            eq_preset: RwSignal::new("flat".to_string()),

            queue_open: RwSignal::new(false),
            now_playing_open: RwSignal::new(false),
            now_playing_drag_p: RwSignal::new(None),
            now_playing_drag_vel: RwSignal::new(0.0),
            eq_open: RwSignal::new(false),
            playlist_picker_track: RwSignal::new(None),
            fallback_picker_track: RwSignal::new(None),

            search_query: RwSignal::new(String::new()),
            search_trigger: RwSignal::new(0),
            page_search_query: RwSignal::new(String::new()),
            active_quality_label: RwSignal::new(None),
            active_source_id: RwSignal::new(None),
            active_lx_label: RwSignal::new(None),
            current_is_cached: RwSignal::new(false),
            current_cache_kind: RwSignal::new(None),
            cached_keys: RwSignal::new(HashSet::new()),
            library_cached_keys: RwSignal::new(HashSet::new()),
            syncing_library_cache: RwSignal::new(false),
            cache_stats: RwSignal::new(CacheStats::default()),

            app_version: RwSignal::new(env!("CARGO_PKG_VERSION").to_string()),
            update_info: RwSignal::new(None),
            checking_update: RwSignal::new(false),
            installing_update: RwSignal::new(false),

            play_generation: RwSignal::new(0),
            last_prefetched_key: RwSignal::new(None),
        };
        provide_context(state);
        state.init_audio_listeners();
        state.init_spectrum_loop();
        state.init_ipc_event_listeners();
        state.init_player_status_reporter();
        state.load_initial_data();
        state
    }

    pub fn use_state() -> Self {
        expect_context::<Self>()
    }

    fn push_nav_entry(self, entry: NavEntry) {
        let cur_idx = self.nav_index.get_untracked();
        let mut pushed = false;
        let mut next_idx = cur_idx;
        self.nav_history.update(|hist| {
            if hist.is_empty() {
                hist.push(entry.clone());
                next_idx = 0;
                pushed = true;
                return;
            }
            let idx = cur_idx.min(hist.len() - 1);
            if hist[idx] == entry {
                next_idx = idx;
                return;
            }
            // If current entry is Playlists with no specific playlist yet and user picks a playlist,
            // fill it in place instead of creating an extra empty Playlists step.
            if hist[idx].page == AppPage::Playlists
                && hist[idx].playlist_id.is_none()
                && entry.page == AppPage::Playlists
                && entry.playlist_id.is_some()
            {
                hist[idx] = entry.clone();
                next_idx = idx;
                return;
            }
            hist.truncate(idx + 1);
            hist.push(entry);
            const MAX_HISTORY: usize = 60;
            if hist.len() > MAX_HISTORY {
                let drop_n = hist.len() - MAX_HISTORY;
                hist.drain(0..drop_n);
            }
            next_idx = hist.len() - 1;
            pushed = true;
        });
        if pushed || next_idx != cur_idx {
            self.nav_index.set(next_idx);
        }
    }

    pub fn navigate_to(self, page: AppPage) {
        self.now_playing_open.set(false);
        let playlist_id = if page == AppPage::Playlists {
            self.selected_playlist_id.get_untracked()
        } else {
            None
        };
        self.active_page.set(page);
        self.push_nav_entry(NavEntry { page, playlist_id });
    }

    pub fn navigate_to_playlist(self, playlist_id: String) {
        self.now_playing_open.set(false);
        self.selected_playlist_id.set(Some(playlist_id.clone()));
        self.active_page.set(AppPage::Playlists);
        self.push_nav_entry(NavEntry {
            page: AppPage::Playlists,
            playlist_id: Some(playlist_id),
        });
    }

    pub fn select_playlist_in_history(self, playlist_id: String) {
        self.selected_playlist_id.set(Some(playlist_id.clone()));
        if self.active_page.get_untracked() == AppPage::Playlists {
            self.push_nav_entry(NavEntry {
                page: AppPage::Playlists,
                playlist_id: Some(playlist_id),
            });
        }
    }

    pub fn can_go_back(self) -> bool {
        self.nav_index.get() > 0 && self.nav_history.with(|h| h.len() > 1)
    }

    pub fn can_go_forward(self) -> bool {
        let idx = self.nav_index.get();
        self.nav_history.with(|h| idx + 1 < h.len())
    }

    pub fn go_back(self) {
        let idx = self.nav_index.get_untracked();
        if idx == 0 {
            return;
        }
        let target_idx = idx - 1;
        let entry = self
            .nav_history
            .with_untracked(|h| h.get(target_idx).cloned());
        if let Some(entry) = entry {
            self.nav_index.set(target_idx);
            self.now_playing_open.set(false);
            if entry.page == AppPage::Playlists {
                if let Some(pid) = entry.playlist_id {
                    self.selected_playlist_id.set(Some(pid));
                }
            }
            self.active_page.set(entry.page);
        }
    }

    pub fn go_forward(self) {
        let idx = self.nav_index.get_untracked();
        let target_idx = idx + 1;
        let entry = self
            .nav_history
            .with_untracked(|h| h.get(target_idx).cloned());
        if let Some(entry) = entry {
            self.nav_index.set(target_idx);
            self.now_playing_open.set(false);
            if entry.page == AppPage::Playlists {
                if let Some(pid) = entry.playlist_id {
                    self.selected_playlist_id.set(Some(pid));
                }
            }
            self.active_page.set(entry.page);
        }
    }

    fn init_audio_listeners(self) {
        tauri_bridge::audio_subscribe(AudioCallbacks {
            on_time_update: Box::new(move |cur, dur| {
                if self.current_ms.get_untracked() != cur {
                    self.current_ms.set(cur);
                }
                if dur > 0 && self.duration_ms.get_untracked() != dur {
                    self.duration_ms.set(dur);
                }
                self.track_listen_progress(cur, dur);
                // Zero-allocation binary search directly on Vec<LyricLine>
                let next_idx = self.lyrics.with_untracked(|lines| {
                    if lines.is_empty() {
                        return None;
                    }
                    let idx = lines.partition_point(|l| l.time_ms <= cur);
                    if idx == 0 {
                        None
                    } else {
                        Some(idx - 1)
                    }
                });
                if self.active_lyric_idx.get_untracked() != next_idx {
                    self.active_lyric_idx.set(next_idx);
                }
            }),
            on_ended: Box::new(move || {
                self.playing.set(false);
                self.handle_track_ended();
            }),
            on_playing: Box::new(move || {
                self.loading.set(false);
                self.playing.set(true);
                self.prefetch_next_track();
            }),
            on_pause: Box::new(move || {
                self.playing.set(false);
            }),
            on_loading: Box::new(move || {
                self.loading.set(true);
            }),
            on_error: Box::new(move |msg| {
                self.loading.set(false);
                self.playing.set(false);
                toast_with(format!("音频播放失败：{msg}"), Tone::Danger, None);
            }),
            on_media_action: Box::new(move |action, ms| match action.as_str() {
                "play" | "pause" => self.toggle_play(),
                "prev" => self.play_prev(),
                "next" => self.play_next(),
                "seek" => self.seek_ms(ms),
                _ => {}
            }),
        });
    }

    fn init_spectrum_loop(self) {
        let raf_cb: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::new(RefCell::new(None));
        let raf_cb_clone = raf_cb.clone();
        let last_tick = Rc::new(RefCell::new(0.0f64));

        *raf_cb.borrow_mut() = Some(Closure::new(move |ts: f64| {
            let should_sample = {
                let mut prev = last_tick.borrow_mut();
                if ts - *prev >= 33.0 {
                    *prev = ts;
                    true
                } else {
                    false
                }
            };
            if should_sample && self.playing.get_untracked() {
                let bars = tauri_bridge::audio_get_spectrum(24);
                self.spectrum.set(bars);
            }
            if let Some(win) = web_sys::window() {
                if let Some(cb) = raf_cb_clone.borrow().as_ref() {
                    let _ = win.request_animation_frame(cb.as_ref().unchecked_ref());
                }
            }
        }));

        if let Some(win) = web_sys::window() {
            if let Some(cb) = raf_cb.borrow().as_ref() {
                let _ = win.request_animation_frame(cb.as_ref().unchecked_ref());
            }
        }
    }

    fn load_initial_data(self) {
        let theme = use_context::<Theme>();
        spawn_local(async move {
            if let Ok(lib) = tauri_bridge::library_load().await {
                self.favorites.set(lib.favorites);
                self.playlists.set(lib.playlists);
                self.history.set(lib.history);
                if let Some(th) = theme {
                    apply_theme_settings(th, &lib.settings);
                }

                // Restore persisted volume, play mode, and EQ
                let saved_vol = lib.settings.volume.clamp(0.0, 1.0);
                self.volume.set(saved_vol);
                tauri_bridge::audio_set_volume(saved_vol);

                let saved_mode = play_mode_from_str(&lib.settings.play_mode);
                self.play_mode.set(saved_mode);

                let saved_preset = if lib.settings.eq_preset.is_empty() {
                    "flat".to_string()
                } else {
                    lib.settings.eq_preset.clone()
                };
                self.eq_preset.set(saved_preset.clone());
                if lib.settings.eq_bands.len() == 10 {
                    let mut arr = [0.0; 10];
                    for (i, v) in lib.settings.eq_bands.iter().take(10).enumerate() {
                        arr[i] = v.clamp(-12.0, 12.0);
                    }
                    self.eq_bands.set(arr);
                    tauri_bridge::audio_set_eq_bands(&arr);
                } else if saved_preset != "flat" {
                    let arr = tauri_bridge::audio_set_eq_preset(&saved_preset);
                    self.eq_bands.set(arr);
                }

                let active_ids = lib.settings.effective_lx_source_ids();
                self.settings.set(lib.settings);
                if let Ok(sources) = tauri_bridge::lx_sources_list().await {
                    self.lx_sources.set(sources);
                }
                if !active_ids.is_empty() {
                    self.sync_lx_sources(active_ids, false).await;
                }
            } else if let Ok(sources) = tauri_bridge::lx_sources_list().await {
                self.lx_sources.set(sources);
            }
            if let Ok(ver) = tauri_bridge::update_get_version().await {
                if !ver.is_empty() {
                    self.app_version.set(ver);
                }
            }
            self.reload_play_stats().await;
            self.refresh_cache_stats();
            self.check_update(true);
        });
    }

    /// 重新加载播放统计（启动时、或清空统计后调用）。
    pub async fn reload_play_stats(self) {
        if let Ok(stats) = tauri_bridge::stats_list().await {
            let counts = stats
                .iter()
                .map(|s| (s.key(), s.play_count))
                .collect::<HashMap<String, u64>>();
            self.play_counts.set(counts);
            self.play_stats.set(stats);
        }
    }

    pub fn play_count_of(self, track_key: &str) -> u64 {
        self.play_counts
            .with(|m| m.get(track_key).copied().unwrap_or(0))
    }

    pub fn clear_play_stats(self) {
        spawn_local(async move {
            match tauri_bridge::stats_clear().await {
                Ok(()) => {
                    self.play_counts.set(HashMap::new());
                    self.play_stats.set(Vec::new());
                    toast_with("已清空播放次数统计", Tone::Success, None);
                }
                Err(err) => {
                    toast_with(format!("清空播放统计失败：{err}"), Tone::Danger, None);
                }
            }
        });
    }

    pub fn check_update(self, silent: bool) {
        if self.checking_update.get_untracked() {
            return;
        }
        self.checking_update.set(true);
        spawn_local(async move {
            match tauri_bridge::update_check().await {
                Ok(info) => {
                    if !info.current_version.is_empty() {
                        self.app_version.set(info.current_version.clone());
                    }
                    let has_new = info.has_update;
                    let latest = info.latest_version.clone();
                    self.update_info.set(Some(info));
                    if has_new {
                        toast_with(
                            format!("发现新版本 v{latest}，可在「设置」中一键安装更新"),
                            Tone::Info,
                            None,
                        );
                    } else if !silent {
                        toast_with(
                            format!("当前已是最新版本 (v{})", self.app_version.get_untracked()),
                            Tone::Success,
                            None,
                        );
                    }
                }
                Err(e) => {
                    if !silent {
                        toast_with(format!("检查更新失败：{e}"), Tone::Warning, None);
                    }
                }
            }
            self.checking_update.set(false);
        });
    }

    pub fn install_update(self) {
        if self.installing_update.get_untracked() {
            return;
        }
        let Some(info) = self.update_info.get_untracked() else {
            return;
        };
        let Some(dl_url) = info.download_url.clone().filter(|s| !s.is_empty()) else {
            // If no setup installer asset is attached, open the GitHub Release page in browser
            let html_url = info.html_url;
            spawn_local(async move {
                let _ = tauri_bridge::update_open_url(Some(&html_url)).await;
            });
            return;
        };
        let asset_name = info.asset_name.clone();
        self.installing_update.set(true);
        toast_with(
            format!("正在下载更新安装包 v{}，请稍候...", info.latest_version),
            Tone::Info,
            None,
        );
        spawn_local(async move {
            match tauri_bridge::update_download_and_install(&dl_url, asset_name.as_deref()).await {
                Ok(_) => {
                    toast_with(
                        "安装包已启动，应用即将自动退出并完成更新...",
                        Tone::Success,
                        None,
                    );
                }
                Err(e) => {
                    toast_with(format!("自动更新失败：{e}"), Tone::Danger, None);
                    self.installing_update.set(false);
                }
            }
        });
    }

    pub fn refresh_cache_stats(self) {
        spawn_local(async move {
            if let Ok(stats) = tauri_bridge::cache_get_stats().await {
                self.cache_stats.set(stats);
            }
            if let Ok(keys) = tauri_bridge::cache_cached_keys().await {
                self.cached_keys.set(keys.into_iter().collect());
            }
            if let Ok(lib_keys) = tauri_bridge::cache_library_cached_keys().await {
                self.library_cached_keys.set(lib_keys.into_iter().collect());
            }
        });
    }

    /// Background-cache newly favorited or playlist-added tracks into the independent library download cache.
    pub fn cache_library_tracks_in_background(self, tracks: Vec<Track>) {
        let settings = self.settings.get_untracked();
        if !settings.library_download_cache_enabled || tracks.is_empty() {
            return;
        }
        let existing_lib = self.library_cached_keys.get_untracked();
        let mut seen = HashSet::new();
        let targets: Vec<Track> = tracks
            .into_iter()
            .filter(|t| {
                t.source != "local"
                    && !existing_lib.contains(&t.key())
                    && seen.insert(t.key())
            })
            .collect();
        if targets.is_empty() {
            return;
        }
        let quality = settings.quality;
        let ordered_lx = self.ordered_ok_lx_ids();

        spawn_local(async move {
            for track in targets {
                let mut lx_url: Option<String> = None;
                let mut target_quality = quality.clone();
                if !ordered_lx.is_empty() {
                    if let Some((u, q, _, _)) = self
                        .try_lx_resolve_with_list(&ordered_lx, &track.source, &track, &quality)
                        .await
                    {
                        lx_url = Some(u);
                        target_quality = q;
                    } else if let Ok(candidates) =
                        tauri_bridge::music_find_fallback_candidates(&track).await
                    {
                        for cand in candidates {
                            if let Some((u, q, _, _)) = self
                                .try_lx_resolve_with_list(&ordered_lx, &cand.source, &cand, &quality)
                                .await
                            {
                                lx_url = Some(u);
                                target_quality = q;
                                break;
                            }
                        }
                    }
                }
                let _ = tauri_bridge::cache_library_ensure_track(
                    &track,
                    Some(&target_quality),
                    lx_url.as_deref(),
                )
                .await;
            }
            self.refresh_cache_stats();
        });
    }

    /// Sync all uncached tracks in Favorites and Playlists into the independent library download cache.
    pub fn sync_all_library_download_cache(self) {
        if self.syncing_library_cache.get_untracked() {
            return;
        }
        let settings = self.settings.get_untracked();
        if !settings.library_download_cache_enabled {
            toast_with("请先开启「收藏与歌单下载缓存」开关", Tone::Warning, None);
            return;
        }

        let mut all_tracks: Vec<Track> = self.favorites.get_untracked();
        for pl in self.playlists.get_untracked() {
            all_tracks.extend(pl.tracks);
        }
        let existing_lib = self.library_cached_keys.get_untracked();
        let mut seen = HashSet::new();
        let pending: Vec<Track> = all_tracks
            .into_iter()
            .filter(|t| {
                t.source != "local"
                    && !existing_lib.contains(&t.key())
                    && seen.insert(t.key())
            })
            .collect();

        if pending.is_empty() {
            toast_with("收藏与歌单曲目均已完成下载缓存", Tone::Success, None);
            return;
        }

        let total = pending.len();
        self.syncing_library_cache.set(true);
        toast(format!("开始后台缓存 {total} 首收藏/歌单曲目…"));

        let quality = settings.quality;
        let ordered_lx = self.ordered_ok_lx_ids();

        spawn_local(async move {
            let _ = tauri_bridge::cache_library_promote_existing().await;
            let refreshed_lib: HashSet<String> = tauri_bridge::cache_library_cached_keys()
                .await
                .map(|v| v.into_iter().collect())
                .unwrap_or_default();

            for track in pending {
                if refreshed_lib.contains(&track.key()) {
                    continue;
                }
                let mut lx_url: Option<String> = None;
                let mut target_quality = quality.clone();
                if !ordered_lx.is_empty() {
                    if let Some((u, q, _, _)) = self
                        .try_lx_resolve_with_list(&ordered_lx, &track.source, &track, &quality)
                        .await
                    {
                        lx_url = Some(u);
                        target_quality = q;
                    } else if let Ok(candidates) =
                        tauri_bridge::music_find_fallback_candidates(&track).await
                    {
                        for cand in candidates {
                            if let Some((u, q, _, _)) = self
                                .try_lx_resolve_with_list(&ordered_lx, &cand.source, &cand, &quality)
                                .await
                            {
                                lx_url = Some(u);
                                target_quality = q;
                                break;
                            }
                        }
                    }
                }
                let _ = tauri_bridge::cache_library_ensure_track(
                    &track,
                    Some(&target_quality),
                    lx_url.as_deref(),
                )
                .await;
            }
            self.syncing_library_cache.set(false);
            self.refresh_cache_stats();
            toast_with(format!("已提交 {total} 首曲目至下载缓存队列"), Tone::Success, None);
        });
    }

    pub fn clear_history(self) {
        self.history.set(Vec::new());
        spawn_local(async move {
            match tauri_bridge::library_clear_history().await {
                Ok(()) => {
                    toast_with("已清空最近播放记录", Tone::Success, None);
                }
                Err(e) => {
                    toast_with(format!("清空历史失败：{e}"), Tone::Danger, None);
                }
            }
        });
    }

    pub fn apply_settings(self, next: AppSettings) {
        if let Some(th) = use_context::<Theme>() {
            apply_theme_settings(th, &next);
        }
        self.settings.set(next.clone());
        spawn_local(async move {
            if let Err(e) = tauri_bridge::settings_save(&next).await {
                toast_with(format!("保存设置失败：{e}"), Tone::Danger, None);
            }
        });
    }

    pub fn is_favorite(self, track_key: &str) -> bool {
        self.favorites
            .with(|favs| favs.iter().any(|t| t.key() == track_key))
    }

    pub fn to_track_items(self, tracks: &[Track]) -> Vec<TrackItem> {
        self.to_track_items_offset(tracks, 0)
    }

    pub fn to_track_items_offset(self, tracks: &[Track], offset: usize) -> Vec<TrackItem> {
        let fav_keys: HashSet<String> = self
            .favorites
            .with(|favs| favs.iter().map(|f| f.key()).collect());
        tracks
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let key = t.key();
                let liked = fav_keys.contains(&key);
                let quality_label = t.qualities.last().cloned();
                TrackItem {
                    id: key,
                    index: offset + i + 1,
                    title: t.name.clone(),
                    artist: t.artist.clone(),
                    album: t.album.clone(),
                    duration: format_duration(t.duration_ms),
                    cover_url: t.cover_url.clone(),
                    source_label: Some(source_label(&t.source).to_string()),
                    quality_label,
                    liked,
                }
            })
            .collect()
    }

    pub fn active_source_badge(self, track_source: &str) -> String {
        let base = source_label(track_source);
        let lx_name = self.active_lx_label.get();
        if let Some(actual) = self.active_source_id.get() {
            if !actual.is_empty() && !actual.eq_ignore_ascii_case(track_source) {
                return match lx_name {
                    Some(lx) if !lx.is_empty() => {
                        format!("{base} · {}({lx})", source_label(&actual))
                    }
                    _ => format!("{base} · {}音源", source_label(&actual)),
                };
            }
        }
        match lx_name {
            Some(lx) if !lx.is_empty() => format!("{base} · {lx}"),
            _ => base.to_string(),
        }
    }

    pub fn ordered_ok_lx_ids(self) -> Vec<(String, String)> {
        let active_ids = self.settings.with_untracked(|s| s.effective_lx_source_ids());
        let runtimes = self.lx_runtimes.get_untracked();
        let meta_map: HashMap<String, String> = self
            .lx_sources
            .with_untracked(|list| list.iter().map(|s| (s.id.clone(), s.name.clone())).collect());
        active_ids
            .into_iter()
            .filter_map(|id| {
                let rt = runtimes.get(&id)?;
                if rt.ok {
                    let name = meta_map
                        .get(&id)
                        .cloned()
                        .filter(|n| !n.is_empty())
                        .unwrap_or_else(|| rt.info.name.clone());
                    Some((id, name))
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn lx_source_supports(self, source_id: &str, platform: &str) -> bool {
        self.lx_runtimes.with_untracked(|m| {
            m.get(source_id)
                .is_some_and(|r| r.ok && r.sources.contains_key(platform))
        })
    }

    pub async fn ensure_lx_source_loaded(self, source_id: &str) -> Result<LxInitResult, String> {
        if let Some(existing) = self
            .lx_runtimes
            .with_untracked(|m| m.get(source_id).filter(|r| r.ok).cloned())
        {
            return Ok(existing);
        }
        let script = tauri_bridge::lx_source_get_script(source_id).await?;
        let res = tauri_bridge::lx_runtime_load_source(source_id, &script).await?;
        self.lx_runtimes.update(|m| {
            m.insert(source_id.to_string(), res.clone());
        });
        self.recompute_lx_summary();
        if res.ok {
            Ok(res)
        } else {
            Err(res
                .error
                .unwrap_or_else(|| "自定义音源初始化未就绪".to_string()))
        }
    }

    pub(crate) async fn try_lx_resolve_with_list(
        self,
        candidates_ids: &[(String, String)],
        platform: &str,
        track: &Track,
        quality: &str,
    ) -> Option<(String, String, String, String)> {
        for (sid, sname) in candidates_ids {
            if !self.lx_source_supports(sid, platform) {
                continue;
            }
            if let Ok(lx_res) =
                tauri_bridge::lx_runtime_request_music_url_with(Some(sid), platform, track, quality)
                    .await
            {
                let probe_ok = tauri_bridge::audio_probe_url(&lx_res.url, None)
                    .await
                    .map(|p| p.ok)
                    .unwrap_or(false);
                if probe_ok {
                    return Some((lx_res.url, lx_res.quality, sid.clone(), sname.clone()));
                }
            }
        }
        None
    }

    pub fn player_track_info(self) -> Option<PlayerTrackInfo> {
        let track = self.current_track.get()?;
        let liked = self.is_favorite(&track.key());
        let quality = self
            .active_quality_label
            .get()
            .or_else(|| Some(self.settings.get().quality));
        let src_badge = self.active_source_badge(&track.source);
        Some(PlayerTrackInfo {
            id: track.key(),
            title: track.name.clone(),
            artist: track.artist.clone(),
            cover_url: track.cover_url.clone(),
            quality_label: quality,
            source_label: Some(src_badge),
            liked,
        })
    }

    pub fn play_tracks(self, tracks: Vec<Track>, start_idx: usize) {
        if tracks.is_empty() {
            return;
        }
        let idx = start_idx.min(tracks.len() - 1);
        self.queue.set(tracks);
        self.shuffle_history.set(Vec::new());
        self.play_at_index(idx);
    }

    #[allow(dead_code)]
    pub fn play_single_track(self, track: Track) {
        let key = track.key();
        let existing = self
            .queue
            .with_untracked(|q| q.iter().position(|t| t.key() == key));
        if let Some(idx) = existing {
            self.play_at_index(idx);
        } else {
            let mut q = self.queue.get_untracked();
            let insert_at = self
                .queue_index
                .get_untracked()
                .map(|i| (i + 1).min(q.len()))
                .unwrap_or(q.len());
            q.insert(insert_at, track);
            self.queue.set(q);
            self.play_at_index(insert_at);
        }
    }

    pub fn play_at_index(self, idx: usize) {
        self.play_at_index_with_source(idx, PlaySourceOverride::Auto);
    }

    pub fn play_track_with_source(
        self,
        track: Track,
        play_list: Option<(Vec<Track>, usize)>,
        queue_index: Option<usize>,
        source_override: PlaySourceOverride,
    ) {
        if let Some(idx) = queue_index {
            self.play_at_index_with_source(idx, source_override);
        } else if let Some((tracks, idx)) = play_list {
            if tracks.is_empty() {
                return;
            }
            let clamped = idx.min(tracks.len() - 1);
            self.queue.set(tracks);
            self.shuffle_history.set(Vec::new());
            self.play_at_index_with_source(clamped, source_override);
        } else {
            let key = track.key();
            let existing = self
                .queue
                .with_untracked(|q| q.iter().position(|t| t.key() == key));
            if let Some(idx) = existing {
                self.play_at_index_with_source(idx, source_override);
            } else {
                let mut q = self.queue.get_untracked();
                let insert_at = self
                    .queue_index
                    .get_untracked()
                    .map(|i| (i + 1).min(q.len()))
                    .unwrap_or(q.len());
                q.insert(insert_at, track);
                self.queue.set(q);
                self.play_at_index_with_source(insert_at, source_override);
            }
        }
    }

    pub fn play_at_index_with_source(self, idx: usize, source_override: PlaySourceOverride) {
        let track = self.queue.with_untracked(|q| q.get(idx).cloned());
        let Some(track) = track else { return };

        let force_reparse = source_override != PlaySourceOverride::Auto;
        if !force_reparse
            && self.current_track.get_untracked().as_ref().map(|t| t.key()) == Some(track.key())
            && self.queue_index.get_untracked() == Some(idx)
            && self.current_ms.get_untracked() > 0
        {
            self.toggle_play();
            return;
        }

        let gen = self.play_generation.get_untracked() + 1;
        self.play_generation.set(gen);

        // Stop previous track synchronously before async URL resolution so old timeupdate
        // events cannot overwrite current_ms / duration_ms of the newly selected track.
        tauri_bridge::audio_stop();

        self.queue_index.set(Some(idx));
        self.current_track.set(Some(track.clone()));
        self.current_ms.set(0);
        self.duration_ms.set(track.duration_ms);
        self.loading.set(true);
        self.playing.set(false);
        self.listen_accum_ms.set(0);
        self.listen_counted.set(false);
        self.last_tick_ms.set(0);
        self.push_shuffle_history(&track.key());
        self.current_is_cached.set(false);
        self.current_cache_kind.set(None);
        self.active_source_id.set(Some(track.source.clone()));
        self.active_lx_label.set(None);
        self.lyrics.set(Vec::new());
        self.active_lyric_idx.set(None);

        let quality = self.settings.get_untracked().quality;
        let ordered_lx = self.ordered_ok_lx_ids();

        // Update history optimistically without reloading the entire library JSON
        let history_track = track.clone();
        self.history.update(|hist| {
            let key = history_track.key();
            hist.retain(|t| t.key() != key);
            hist.insert(0, history_track.clone());
            if hist.len() > 200 {
                hist.truncate(200);
            }
        });
        spawn_local(async move {
            let _ = tauri_bridge::library_record_history(&history_track).await;
        });

        // Fetch lyrics in parallel (check disk cache first!)
        let lyric_track = track.clone();
        let lyric_lx = ordered_lx.clone();
        let lyric_override = source_override.clone();
        spawn_local(async move {
            let lyric_res = match tauri_bridge::cache_lookup_lyric(&lyric_track).await {
                Ok(Some(cached)) if !cached.lyric.trim().is_empty() => Ok(cached),
                _ => {
                    let mut lx_lyric: Option<LyricData> = None;
                    if lyric_override != PlaySourceOverride::BuiltinOnly {
                        let target_ids: Vec<String> = match &lyric_override {
                            PlaySourceOverride::LxSource(sid) => vec![sid.clone()],
                            _ => lyric_lx
                                .iter()
                                .filter(|(sid, _)| self.lx_source_supports(sid, &lyric_track.source))
                                .map(|(sid, _)| sid.clone())
                                .collect(),
                        };
                        for sid in target_ids {
                            if !self.lx_source_supports(&sid, &lyric_track.source) {
                                continue;
                            }
                            if let Ok(mut data) = tauri_bridge::lx_runtime_request_lyric_with(
                                Some(&sid),
                                &lyric_track.source,
                                &lyric_track,
                            )
                            .await
                            {
                                if !data.lyric.trim().is_empty() {
                                    let has_trans = data
                                        .tlyric
                                        .as_deref()
                                        .is_some_and(|t| !t.trim().is_empty());
                                    if !has_trans {
                                        if let Ok(fallback) =
                                            tauri_bridge::music_get_lyric(&lyric_track).await
                                        {
                                            if fallback
                                                .tlyric
                                                .as_deref()
                                                .is_some_and(|t| !t.trim().is_empty())
                                            {
                                                data = if !fallback.lyric.trim().is_empty() {
                                                    fallback
                                                } else {
                                                    LyricData {
                                                        lyric: data.lyric,
                                                        tlyric: fallback.tlyric,
                                                        rlyric: data.rlyric.or(fallback.rlyric),
                                                    }
                                                };
                                            }
                                        }
                                    }
                                    let _ = tauri_bridge::cache_save_lyric(&lyric_track, &data).await;
                                    lx_lyric = Some(data);
                                    break;
                                }
                            }
                        }
                    }
                    match lx_lyric {
                        Some(data) => Ok(data),
                        None => tauri_bridge::music_get_lyric(&lyric_track).await,
                    }
                }
            };
            if self.play_generation.get_untracked() != gen {
                return;
            }
            if let Ok(data) = lyric_res {
                let parsed = parse_lrc(&data.lyric, data.tlyric.as_deref());
                let converted = parsed
                    .into_iter()
                    .map(|l| LyricLine {
                        time_ms: l.time_ms,
                        text: l.text,
                        translation: l.translation,
                    })
                    .collect();
                self.lyrics.set(converted);
            }
        });

        // Resolve playable stream URL:
        // 1. Disk audio cache first (when Auto)
        // 2. Specified or enabled LX custom sources in priority order (+ cross-source LX fallback)
        // 3. Built-in music engine (also auto-caches in background)
        spawn_local(async move {
            let mut resolved_url: Option<String> = None;
            let mut resolved_quality = quality.clone();
            let mut resolved_source = track.source.clone();
            let mut resolved_lx_name: Option<String> = None;
            let mut from_cache = false;
            let mut cache_kind: Option<String> = None;
            let mut from_lx = false;

            if !force_reparse && track.source != "local" {
                if let Ok(Some(cached_info)) =
                    tauri_bridge::cache_lookup_audio(&track, Some(&quality)).await
                {
                    resolved_quality = cached_info.quality;
                    resolved_source = cached_info.source;
                    resolved_url = Some(cached_info.proxy_url);
                    from_cache = true;
                    cache_kind = cached_info.cache_kind;
                }
            }

            if resolved_url.is_none() && track.source != "local" {
                match &source_override {
                    PlaySourceOverride::BuiltinOnly => {
                        let _ = tauri_bridge::cache_invalidate_track(&track).await;
                        match tauri_bridge::music_get_url_uncached(&track, Some(&quality)).await {
                            Ok(info) => {
                                resolved_quality = info.quality;
                                resolved_source = info.source;
                                from_cache = info.cached;
                                cache_kind = info.cache_kind;
                                resolved_url = Some(if info.proxy_url.is_empty() {
                                    info.url
                                } else {
                                    info.proxy_url
                                });
                            }
                            Err(err) => {
                                if self.play_generation.get_untracked() == gen {
                                    self.loading.set(false);
                                    toast_with(format!("内置音源无法播放：{err}"), Tone::Danger, None);
                                }
                                return;
                            }
                        }
                    }
                    PlaySourceOverride::LxSource(target_id) => {
                        let target_name = self.lx_sources.with_untracked(|list| {
                            list.iter()
                                .find(|s| &s.id == target_id)
                                .map(|s| s.name.clone())
                                .unwrap_or_else(|| "自定义音源".to_string())
                        });
                        if let Err(err) = self.ensure_lx_source_loaded(target_id).await {
                            if self.play_generation.get_untracked() == gen {
                                self.loading.set(false);
                                toast_with(
                                    format!("加载音源「{target_name}」失败：{err}"),
                                    Tone::Danger,
                                    None,
                                );
                            }
                            return;
                        }
                        let single_list = vec![(target_id.clone(), target_name.clone())];
                        let mut hit = self
                            .try_lx_resolve_with_list(&single_list, &track.source, &track, &quality)
                            .await
                            .map(|(u, q, _sid, sname)| (u, q, track.source.clone(), sname, None));

                        if hit.is_none() {
                            if let Ok(candidates) =
                                tauri_bridge::music_find_fallback_candidates(&track).await
                            {
                                for cand in candidates {
                                    if let Some((u, q, _sid, sname)) = self
                                        .try_lx_resolve_with_list(
                                            &single_list,
                                            &cand.source,
                                            &cand,
                                            &quality,
                                        )
                                        .await
                                    {
                                        hit = Some((
                                            u,
                                            q,
                                            cand.source.clone(),
                                            sname,
                                            cand.cover_url.clone(),
                                        ));
                                        break;
                                    }
                                }
                            }
                        }

                        if let Some((u, q, actual_src, sname, cand_cover)) = hit {
                            let _ = tauri_bridge::cache_invalidate_track(&track).await;
                            resolved_url = Some(
                                tauri_bridge::audio_proxy_register(
                                    &u,
                                    None,
                                    Some(&track),
                                    Some(&q),
                                    Some(&actual_src),
                                )
                                .await
                                .unwrap_or(u),
                            );
                            resolved_quality = q;
                            resolved_source = actual_src;
                            resolved_lx_name = Some(sname);
                            from_lx = true;
                            if track.cover_url.is_none() && cand_cover.is_some()
                                && self.play_generation.get_untracked() == gen
                            {
                                self.current_track.update(|cur| {
                                    if let Some(t) = cur {
                                        if t.cover_url.is_none() {
                                            t.cover_url = cand_cover;
                                        }
                                    }
                                });
                            }
                        } else {
                            if self.play_generation.get_untracked() == gen {
                                self.loading.set(false);
                                toast_with(
                                    format!("音源「{target_name}」未能解析该曲目"),
                                    Tone::Warning,
                                    None,
                                );
                            }
                            return;
                        }
                    }
                    PlaySourceOverride::Auto => {
                        if !ordered_lx.is_empty() {
                            // 2a. Try enabled LX custom sources in priority order on native platform
                            if let Some((u, q, _sid, sname)) = self
                                .try_lx_resolve_with_list(
                                    &ordered_lx,
                                    &track.source,
                                    &track,
                                    &quality,
                                )
                                .await
                            {
                                resolved_url = Some(
                                    tauri_bridge::audio_proxy_register(
                                        &u,
                                        None,
                                        Some(&track),
                                        Some(&q),
                                        Some(&track.source),
                                    )
                                    .await
                                    .unwrap_or(u),
                                );
                                resolved_quality = q;
                                resolved_source = track.source.clone();
                                resolved_lx_name = Some(sname);
                                from_lx = true;
                            }

                            // 2b. Cross-source candidates across all enabled LX custom sources
                            if resolved_url.is_none() {
                                if let Ok(candidates) =
                                    tauri_bridge::music_find_fallback_candidates(&track).await
                                {
                                    for cand in candidates {
                                        if let Some((u, q, _sid, sname)) = self
                                            .try_lx_resolve_with_list(
                                                &ordered_lx,
                                                &cand.source,
                                                &cand,
                                                &quality,
                                            )
                                            .await
                                        {
                                            resolved_url = Some(
                                                tauri_bridge::audio_proxy_register(
                                                    &u,
                                                    None,
                                                    Some(&track),
                                                    Some(&q),
                                                    Some(&cand.source),
                                                )
                                                .await
                                                .unwrap_or(u),
                                            );
                                            resolved_quality = q;
                                            resolved_source = cand.source.clone();
                                            resolved_lx_name = Some(sname);
                                            from_lx = true;
                                            if track.cover_url.is_none()
                                                && cand.cover_url.is_some()
                                                && self.play_generation.get_untracked() == gen
                                            {
                                                self.current_track.update(|cur| {
                                                    if let Some(t) = cur {
                                                        if t.cover_url.is_none() {
                                                            t.cover_url = cand.cover_url.clone();
                                                        }
                                                    }
                                                });
                                            }
                                            break;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if resolved_url.is_none() {
                match tauri_bridge::music_get_url(&track, Some(&quality)).await {
                    Ok(info) => {
                        resolved_quality = info.quality;
                        resolved_source = info.source;
                        from_cache = info.cached;
                        cache_kind = info.cache_kind;
                        resolved_url = Some(if info.proxy_url.is_empty() {
                            info.url
                        } else {
                            info.proxy_url
                        });
                    }
                    Err(err) => {
                        if self.play_generation.get_untracked() == gen {
                            self.loading.set(false);
                            toast_with(format!("无法获取音频流：{err}"), Tone::Danger, None);
                        }
                        return;
                    }
                }
            }

            if self.play_generation.get_untracked() != gen {
                return;
            }

            if let Some(url) = resolved_url {
                self.active_quality_label.set(Some(resolved_quality.clone()));
                self.active_source_id.set(Some(resolved_source));
                self.active_lx_label.set(resolved_lx_name);
                self.current_is_cached.set(from_cache);
                self.current_cache_kind.set(cache_kind.clone());
                if let Err(err) = tauri_bridge::audio_load_and_play(&url, &track).await {
                    // If a cached file or custom LX source stream failed to decode/play,
                    // automatically fall back to the built-in music engine once (when in Auto).
                    if (from_cache || from_lx)
                        && !matches!(source_override, PlaySourceOverride::BuiltinOnly)
                        && self.play_generation.get_untracked() == gen
                    {
                        if from_cache {
                            let _ = tauri_bridge::cache_invalidate_track(&track).await;
                            self.current_is_cached.set(false);
                            self.current_cache_kind.set(None);
                        }
                        if let Ok(info) = tauri_bridge::music_get_url(&track, Some(&quality)).await {
                            let retry_url = if info.proxy_url.is_empty() {
                                info.url
                            } else {
                                info.proxy_url
                            };
                            self.active_quality_label.set(Some(info.quality));
                            self.active_source_id.set(Some(info.source));
                            self.active_lx_label.set(None);
                            if tauri_bridge::audio_load_and_play(&retry_url, &track)
                                .await
                                .is_ok()
                            {
                                return;
                            }
                        }
                    }
                    if self.play_generation.get_untracked() == gen {
                        self.loading.set(false);
                        self.playing.set(false);
                        toast_with(format!("播放失败：{err}"), Tone::Warning, None);
                    }
                } else if from_cache {
                    let key = track.key();
                    self.cached_keys.update(|s| {
                        s.insert(key.clone());
                    });
                    if cache_kind.as_deref() == Some("library") {
                        self.library_cached_keys.update(|s| {
                            s.insert(key);
                        });
                    }
                } else if track.source != "local"
                    && self.settings.with_untracked(|s| {
                        s.cache_enabled || s.library_download_cache_enabled
                    })
                {
                    // Refresh cache keys lightly after background caching starts
                    self.refresh_cache_stats();
                }
            }
        });
    }

    fn prefetch_next_track(self) {
        let settings = self.settings.get_untracked();
        if !settings.cache_enabled || !settings.prefetch_next {
            return;
        }
        let mode = self.play_mode.get_untracked();
        if matches!(mode, PlayMode::LoopOne | PlayMode::Shuffle) {
            return;
        }
        let next_track = self.queue.with_untracked(|q| {
            let len = q.len();
            if len <= 1 {
                return None;
            }
            let cur = self.queue_index.get_untracked()?;
            let next_idx = match mode {
                PlayMode::Sequential => {
                    if cur + 1 < len {
                        cur + 1
                    } else {
                        return None;
                    }
                }
                _ => (cur + 1) % len,
            };
            q.get(next_idx).cloned()
        });
        let Some(track) = next_track else { return };
        if track.source == "local" {
            return;
        }
        let key = track.key();
        if self.last_prefetched_key.get_untracked().as_deref() == Some(key.as_str()) {
            return;
        }
        if self.cached_keys.with_untracked(|s| s.contains(&key)) {
            return;
        }
        self.last_prefetched_key.set(Some(key));

        let quality = settings.quality;
        let ordered_lx = self.ordered_ok_lx_ids();

        spawn_local(async move {
            let mut lx_url: Option<String> = None;
            let mut target_quality = quality.clone();
            if !ordered_lx.is_empty() {
                if let Some((u, q, _, _)) = self
                    .try_lx_resolve_with_list(&ordered_lx, &track.source, &track, &quality)
                    .await
                {
                    lx_url = Some(u);
                    target_quality = q;
                }
            }
            let _ = tauri_bridge::cache_prefetch_track(
                &track,
                Some(&target_quality),
                lx_url.as_deref(),
            )
            .await;
        });
    }

    pub fn toggle_play(self) {
        if self.playing.get_untracked() {
            tauri_bridge::audio_pause();
            self.playing.set(false);
        } else if self.current_track.with_untracked(|t| t.is_some()) {
            spawn_local(async move {
                if let Err(err) = tauri_bridge::audio_play().await {
                    toast_with(format!("恢复播放失败：{err}"), Tone::Warning, None);
                }
            });
        }
    }

    /// 累加本次播放的有效收听时长，达到阈值后把播放次数 +1。
    ///
    /// 只累计「连续前进」的小步增量（<= 3s），因此拖动进度条、切换音源导致的跳变
    /// 不会被误算成收听时长；每首歌每次播放最多计一次。
    fn track_listen_progress(self, cur: u64, dur: u64) {
        let prev = self.last_tick_ms.get_untracked();
        self.last_tick_ms.set(cur);

        if !self.playing.get_untracked() || self.listen_counted.get_untracked() {
            return;
        }
        let Some(track) = self.current_track.get_untracked() else {
            return;
        };
        let delta = cur.saturating_sub(prev);
        if delta == 0 || delta > 3_000 {
            return;
        }
        let accum = self.listen_accum_ms.get_untracked().saturating_add(delta);
        self.listen_accum_ms.set(accum);

        let effective_dur = if dur > 0 { dur } else { track.duration_ms };
        if accum < play_count_threshold(effective_dur) {
            return;
        }
        self.listen_counted.set(true);

        let key = track.key();
        // 乐观更新，UI 立即显示新的播放次数
        self.play_counts.update(|map| {
            let slot = map.entry(key.clone()).or_insert(0);
            *slot = slot.saturating_add(1);
        });
        spawn_local(async move {
            match tauri_bridge::stats_record_play(&track, accum).await {
                Ok(stat) => {
                    let stat_key = stat.track.key();
                    self.play_counts
                        .update(|map| {
                            map.insert(stat_key.clone(), stat.play_count);
                        });
                    self.play_stats.update(|list| {
                        if let Some(slot) = list.iter_mut().find(|s| s.key() == stat_key) {
                            *slot = stat;
                        } else {
                            list.push(stat);
                        }
                        list.sort_by(|a, b| {
                            b.play_count
                                .cmp(&a.play_count)
                                .then_with(|| b.last_played_at.cmp(&a.last_played_at))
                        });
                    });
                }
                Err(err) => {
                    web_sys::console::warn_1(
                        &wasm_bindgen::JsValue::from_str(&format!("记录播放次数失败：{err}")),
                    );
                }
            }
        });
    }

    /// 随机模式下记录一次「真实播放」的历史，支持上一曲回退。
    fn push_shuffle_history(self, key: &str) {
        if self.play_mode.get_untracked() != PlayMode::Shuffle {
            return;
        }
        self.shuffle_history.update(|hist| {
            if hist.last().map(|k| k.as_str() == key).unwrap_or(false) {
                return;
            }
            hist.push(key.to_string());
            const MAX_HISTORY: usize = 500;
            if hist.len() > MAX_HISTORY {
                let drop_n = hist.len() - MAX_HISTORY;
                hist.drain(0..drop_n);
            }
        });
    }

    /// 从随机播放历史中取出真正意义上的上一首（跳过已不在队列里的曲目）。
    fn take_shuffle_prev(self, cur_key: Option<&str>) -> Option<String> {
        let queue_keys: HashSet<String> = self
            .queue
            .with_untracked(|q| q.iter().map(|t| t.key()).collect());
        let mut target = None;
        self.shuffle_history.update(|hist| {
            if let Some(cur) = cur_key {
                if hist.last().map(|k| k.as_str() == cur).unwrap_or(false) {
                    hist.pop();
                }
            }
            while let Some(prev) = hist.pop() {
                if queue_keys.contains(&prev) {
                    target = Some(prev);
                    break;
                }
            }
        });
        target
    }

    fn handle_track_ended(self) {
        let mode = self.play_mode.get_untracked();
        let len = self.queue.with_untracked(|q| q.len());
        if len == 0 {
            return;
        }
        let cur = self.queue_index.get_untracked().unwrap_or(0);
        match mode {
            PlayMode::LoopOne => {
                // 单曲循环重新开始时重置计数窗口，让每一轮完整播放都能计入统计
                self.listen_accum_ms.set(0);
                self.listen_counted.set(false);
                self.last_tick_ms.set(0);
                self.seek_ms(0);
                let _ = spawn_local(async move {
                    let _ = tauri_bridge::audio_play().await;
                });
            }
            PlayMode::Sequential => {
                if cur + 1 < len {
                    self.play_at_index(cur + 1);
                } else {
                    self.playing.set(false);
                }
            }
            PlayMode::LoopList => {
                let next = (cur + 1) % len;
                self.play_at_index(next);
            }
            PlayMode::Shuffle => {
                if len == 1 {
                    self.listen_accum_ms.set(0);
                    self.listen_counted.set(false);
                    self.last_tick_ms.set(0);
                    self.seek_ms(0);
                    spawn_local(async move {
                        let _ = tauri_bridge::audio_play().await;
                    });
                } else {
                    let r = (js_sys::Math::random() * len as f64).floor() as usize;
                    let next = if r == cur { (cur + 1) % len } else { r };
                    self.play_at_index(next);
                }
            }
        }
    }

    pub fn play_next(self) {
        let len = self.queue.with_untracked(|q| q.len());
        if len == 0 {
            return;
        }
        let cur = self.queue_index.get_untracked().unwrap_or(0);
        let next = match self.play_mode.get_untracked() {
            PlayMode::Shuffle if len > 1 => {
                let r = (js_sys::Math::random() * len as f64).floor() as usize;
                if r == cur {
                    (cur + 1) % len
                } else {
                    r
                }
            }
            _ => (cur + 1) % len,
        };
        if next == cur {
            // 队列只有一首歌：下一曲从头重播，而不是把自己暂停掉
            self.restart_current();
            return;
        }
        self.play_at_index(next);
    }

    pub fn play_prev(self) {
        let len = self.queue.with_untracked(|q| q.len());
        if len == 0 {
            return;
        }
        // 随机模式：下一曲是随机的，但上一曲必须回到「真正播放过的上一首」
        if self.play_mode.get_untracked() == PlayMode::Shuffle {
            let cur_key = self.current_track.with_untracked(|t| t.as_ref().map(|x| x.key()));
            if let Some(prev_key) = self.take_shuffle_prev(cur_key.as_deref()) {
                if let Some(idx) = self
                    .queue
                    .with_untracked(|q| q.iter().position(|t| t.key() == prev_key))
                {
                    self.play_at_index(idx);
                    return;
                }
            }
        }
        let cur = self.queue_index.get_untracked().unwrap_or(0);
        let prev = if cur == 0 { len - 1 } else { cur - 1 };
        if prev == cur {
            self.restart_current();
            return;
        }
        self.play_at_index(prev);
    }

    /// 单曲队列下重播当前曲目（seek 到 0 并继续播放）。
    fn restart_current(self) {
        self.seek_ms(0);
        spawn_local(async move {
            let _ = tauri_bridge::audio_play().await;
        });
    }

    pub fn seek_ms(self, ms: u64) {
        self.current_ms.set(ms);
        tauri_bridge::audio_seek(ms);
    }

    pub fn set_volume(self, vol: f64) {
        let v = vol.clamp(0.0, 1.0);
        self.volume.set(v);
        if v > 0.0 && self.muted.get_untracked() {
            self.muted.set(false);
            tauri_bridge::audio_set_muted(false);
        }
        tauri_bridge::audio_set_volume(v);
        let mut next = self.settings.get_untracked();
        if (next.volume - v).abs() >= 0.02 {
            next.volume = (v * 100.0).round() / 100.0;
            self.settings.set(next.clone());
            spawn_local(async move {
                let _ = tauri_bridge::settings_save(&next).await;
            });
        }
    }

    pub fn toggle_mute(self) {
        let next = !self.muted.get_untracked();
        self.muted.set(next);
        tauri_bridge::audio_set_muted(next);
    }

    pub fn cycle_play_mode(self) {
        let next = self.play_mode.get_untracked().next();
        self.play_mode.set(next);
        // 切换到随机模式时，以当前曲目作为随机历史的起点；切走时清空历史
        if next == PlayMode::Shuffle {
            let cur_key = self.current_track.with_untracked(|t| t.as_ref().map(|x| x.key()));
            self.shuffle_history.set(cur_key.into_iter().collect());
        } else {
            self.shuffle_history.set(Vec::new());
        }
        let mut settings = self.settings.get_untracked();
        settings.play_mode = play_mode_to_str(next).to_string();
        self.settings.set(settings.clone());
        spawn_local(async move {
            let _ = tauri_bridge::settings_save(&settings).await;
        });
    }

    pub fn toggle_favorite(self, track: Track) {
        let key = track.key();
        let was_fav = self.is_favorite(&key);
        self.favorites.update(|favs| {
            if was_fav {
                favs.retain(|t| t.key() != key);
            } else {
                favs.insert(0, track.clone());
            }
        });
        spawn_local(async move {
            match tauri_bridge::library_toggle_favorite(&track).await {
                Ok(now_fav) => {
                    if now_fav {
                        self.cache_library_tracks_in_background(vec![track]);
                    } else {
                        self.refresh_cache_stats();
                    }
                    toast_with(
                        if now_fav {
                            "已添加到我喜欢的音乐"
                        } else {
                            "已取消喜欢"
                        },
                        Tone::Success,
                        None,
                    );
                }
                Err(err) => {
                    toast_with(format!("收藏操作失败：{err}"), Tone::Danger, None);
                }
            }
        });
    }

    pub fn add_to_queue(self, track: Track) {
        let key = track.key();
        let already = self
            .queue
            .with_untracked(|q| q.iter().any(|t| t.key() == key));
        if already {
            toast("该曲目已在播放队列中");
            return;
        }
        let name = track.name.clone();
        self.queue.update(|q| q.push(track));
        toast_with(format!("已加入队列：{name}"), Tone::Success, None);
    }

    pub fn remove_from_queue(self, idx: usize) {
        self.queue.update(|q| {
            if idx < q.len() {
                q.remove(idx);
            }
        });
        if let Some(cur) = self.queue_index.get_untracked() {
            if idx < cur {
                self.queue_index.set(Some(cur - 1));
            } else if idx == cur {
                let len = self.queue.with_untracked(|q| q.len());
                if len == 0 {
                    self.queue_index.set(None);
                } else {
                    self.play_at_index(cur.min(len - 1));
                }
            }
        }
    }

    pub fn clear_queue(self) {
        self.queue.set(Vec::new());
        self.queue_index.set(None);
        self.shuffle_history.set(Vec::new());
    }

    pub fn download_track(self, track: Track) {
        let q = self.settings.get_untracked().quality;
        let ordered_lx = self.ordered_ok_lx_ids();

        toast(format!("开始下载：{}", track.name));
        spawn_local(async move {
            let mut lx_stream_url: Option<String> = None;
            let mut download_quality = q.clone();
            if !ordered_lx.is_empty() && track.source != "local" {
                if let Some((u, res_q, _, _)) = self
                    .try_lx_resolve_with_list(&ordered_lx, &track.source, &track, &q)
                    .await
                {
                    lx_stream_url = Some(u);
                    download_quality = res_q;
                }
                if lx_stream_url.is_none() {
                    if let Ok(candidates) = tauri_bridge::music_find_fallback_candidates(&track).await {
                        for cand in candidates {
                            if let Some((u, res_q, _, _)) = self
                                .try_lx_resolve_with_list(&ordered_lx, &cand.source, &cand, &q)
                                .await
                            {
                                lx_stream_url = Some(u);
                                download_quality = res_q;
                                break;
                            }
                        }
                    }
                }
            }

            match tauri_bridge::track_download(&track, Some(&download_quality), lx_stream_url.as_deref()).await {
                Ok(rec) => {
                    toast_with(
                        format!("下载完成：{} ({})", rec.track.name, rec.quality),
                        Tone::Success,
                        None,
                    );
                }
                Err(err) => {
                    toast_with(format!("下载失败：{err}"), Tone::Danger, None);
                }
            }
        });
    }

    pub fn set_eq_band(self, idx: usize, db: f64) {
        self.eq_bands.update(|b| {
            if idx < 10 {
                b[idx] = db.clamp(-12.0, 12.0);
            }
        });
        self.eq_preset.set("custom".to_string());
        let bands = self.eq_bands.get_untracked();
        tauri_bridge::audio_set_eq_bands(&bands);
        let mut settings = self.settings.get_untracked();
        settings.eq_preset = "custom".to_string();
        settings.eq_bands = bands.to_vec();
        self.settings.set(settings.clone());
        spawn_local(async move {
            let _ = tauri_bridge::settings_save(&settings).await;
        });
    }

    pub fn apply_eq_preset(self, preset: &str) {
        let bands = tauri_bridge::audio_set_eq_preset(preset);
        self.eq_bands.set(bands);
        self.eq_preset.set(preset.to_string());
        let mut settings = self.settings.get_untracked();
        settings.eq_preset = preset.to_string();
        settings.eq_bands = bands.to_vec();
        self.settings.set(settings.clone());
        spawn_local(async move {
            let _ = tauri_bridge::settings_save(&settings).await;
        });
    }

    fn recompute_lx_summary(self) {
        let active_ids = self.settings.with_untracked(|s| s.effective_lx_source_ids());
        let runtimes = self.lx_runtimes.get_untracked();

        let mut supported: Vec<String> = Vec::new();
        let mut first_ok: Option<LxInitResult> = None;
        let mut first_err: Option<LxInitResult> = None;

        for id in &active_ids {
            if let Some(rt) = runtimes.get(id) {
                if rt.ok {
                    if first_ok.is_none() {
                        first_ok = Some(rt.clone());
                    }
                    for k in rt.sources.keys() {
                        if !supported.contains(k) {
                            supported.push(k.clone());
                        }
                    }
                } else if first_err.is_none() {
                    first_err = Some(rt.clone());
                }
            }
        }
        self.lx_supported_sources.set(supported);
        self.lx_active_info.set(first_ok.or(first_err));
    }

    pub fn enable_lx_source(self, id: String) {
        let mut active = self.settings.with_untracked(|s| s.effective_lx_source_ids());
        if !active.contains(&id) {
            active.push(id);
        }
        self.set_active_lx_sources(active, true);
    }

    pub fn toggle_lx_source_enabled(self, id: String, enabled: bool) {
        let mut active = self.settings.with_untracked(|s| s.effective_lx_source_ids());
        if enabled {
            if !active.contains(&id) {
                // Keep relative priority matching lx_sources order
                let order: Vec<String> = self
                    .lx_sources
                    .with_untracked(|list| list.iter().map(|s| s.id.clone()).collect());
                active.push(id);
                active.sort_by_key(|aid| order.iter().position(|x| x == aid).unwrap_or(usize::MAX));
            }
        } else {
            active.retain(|x| x != &id);
        }
        self.set_active_lx_sources(active, true);
    }

    pub fn deactivate_all_lx_sources(self) {
        self.set_active_lx_sources(Vec::new(), false);
        toast("已停用全部自定义音源");
    }

    pub fn retry_lx_source(self, id: String) {
        spawn_local(async move {
            tauri_bridge::lx_runtime_unload_source(&id);
            let res = self.load_single_lx_source(&id, true).await;
            if res.is_some() {
                self.recompute_lx_summary();
            }
        });
    }

    pub fn set_active_lx_sources(self, ids: Vec<String>, show_toast: bool) {
        spawn_local(async move {
            match tauri_bridge::lx_sources_set_active_list(&ids).await {
                Ok(saved_ids) => {
                    self.settings.update(|s| {
                        s.active_lx_source_ids = Some(saved_ids.clone());
                        s.active_lx_source_id = saved_ids.first().cloned();
                    });
                    self.lx_sources.update(|list| {
                        for src in list.iter_mut() {
                            src.enabled = saved_ids.contains(&src.id);
                        }
                    });
                    self.sync_lx_sources(saved_ids, show_toast).await;
                }
                Err(e) => {
                    toast_with(format!("更新音源启用状态失败：{e}"), Tone::Danger, None);
                }
            }
        });
    }

    pub fn reorder_lx_sources_list(self, ordered_ids: Vec<String>) {
        spawn_local(async move {
            match tauri_bridge::lx_sources_reorder(&ordered_ids).await {
                Ok(new_list) => {
                    let aligned_active: Vec<String> = new_list
                        .iter()
                        .filter(|s| s.enabled)
                        .map(|s| s.id.clone())
                        .collect();
                    self.lx_sources.set(new_list);
                    self.settings.update(|s| {
                        s.active_lx_source_ids = Some(aligned_active.clone());
                        s.active_lx_source_id = aligned_active.first().cloned();
                    });
                    self.recompute_lx_summary();
                }
                Err(e) => {
                    toast_with(format!("调整音源优先级失败：{e}"), Tone::Danger, None);
                }
            }
        });
    }

    pub fn set_primary_lx_source(self, id: String) {
        spawn_local(async move {
            match tauri_bridge::lx_source_set_primary(&id).await {
                Ok(new_list) => {
                    let aligned_active: Vec<String> = new_list
                        .iter()
                        .filter(|s| s.enabled)
                        .map(|s| s.id.clone())
                        .collect();
                    let primary_name = new_list
                        .iter()
                        .find(|s| s.id == id)
                        .map(|s| s.name.clone())
                        .unwrap_or_else(|| "自定义音源".to_string());
                    self.lx_sources.set(new_list);
                    self.settings.update(|s| {
                        s.active_lx_source_ids = Some(aligned_active.clone());
                        s.active_lx_source_id = aligned_active.first().cloned();
                    });
                    self.sync_lx_sources(aligned_active, false).await;
                    toast_with(format!("已将「{primary_name}」设为主音源"), Tone::Success, None);
                }
                Err(e) => {
                    toast_with(format!("设置主音源失败：{e}"), Tone::Danger, None);
                }
            }
        });
    }

    #[allow(dead_code)]
    pub fn activate_lx_source(self, id: Option<String>) {
        match id {
            None => self.deactivate_all_lx_sources(),
            Some(source_id) => self.enable_lx_source(source_id),
        }
    }

    async fn load_single_lx_source(self, source_id: &str, show_toast: bool) -> Option<LxInitResult> {
        match tauri_bridge::lx_source_get_script(source_id).await {
            Ok(script) => match tauri_bridge::lx_runtime_load_source(source_id, &script).await {
                Ok(res) => {
                    let ok = res.ok;
                    let err = res.error.clone();
                    let name = res.info.name.clone();
                    self.lx_runtimes.update(|m| {
                        m.insert(source_id.to_string(), res.clone());
                    });
                    if show_toast {
                        if ok {
                            toast_with(format!("自定义音源「{name}」已启用"), Tone::Success, None);
                        } else {
                            toast_with(
                                format!(
                                    "音源「{name}」加载未就绪：{}",
                                    err.unwrap_or_else(|| "未知错误".into())
                                ),
                                Tone::Warning,
                                None,
                            );
                        }
                    }
                    Some(res)
                }
                Err(e) => {
                    let fail = LxInitResult {
                        id: source_id.to_string(),
                        ok: false,
                        error: Some(e.clone()),
                        ..Default::default()
                    };
                    self.lx_runtimes.update(|m| {
                        m.insert(source_id.to_string(), fail);
                    });
                    if show_toast {
                        toast_with(format!("音源运行失败：{e}"), Tone::Danger, None);
                    }
                    None
                }
            },
            Err(e) => {
                let fail = LxInitResult {
                    id: source_id.to_string(),
                    ok: false,
                    error: Some(e.clone()),
                    ..Default::default()
                };
                self.lx_runtimes.update(|m| {
                    m.insert(source_id.to_string(), fail);
                });
                if show_toast {
                    toast_with(format!("读取音源脚本失败：{e}"), Tone::Danger, None);
                }
                None
            }
        }
    }

    pub async fn sync_lx_sources(self, active_ids: Vec<String>, show_toast: bool) {
        // Unload runtimes that are no longer in active_ids
        let currently_loaded: Vec<String> = self
            .lx_runtimes
            .with_untracked(|m| m.keys().cloned().collect());
        for old_id in currently_loaded {
            if !active_ids.contains(&old_id) {
                tauri_bridge::lx_runtime_unload_source(&old_id);
                self.lx_runtimes.update(|m| {
                    m.remove(&old_id);
                });
            }
        }

        // Load any enabled sources that aren't currently ok in runtimes.
        // NOTE: On transient failure, we intentionally preserve user's enabled selection
        // in AppSettings so startup timeouts do NOT wipe active sources!
        let to_load: Vec<String> = {
            let rt_map = self.lx_runtimes.get_untracked();
            active_ids
                .iter()
                .filter(|id| !rt_map.get(*id).is_some_and(|r| r.ok))
                .cloned()
                .collect()
        };

        for sid in to_load {
            let state_copy = self;
            spawn_local(async move {
                state_copy.load_single_lx_source(&sid, show_toast).await;
                state_copy.recompute_lx_summary();
            });
        }
        self.recompute_lx_summary();
    }

    pub async fn apply_backup_summary(
        self,
        summary: BackupApplySummary,
        theme: Option<Theme>,
        reload_lx_runtimes: bool,
    ) {
        let BackupApplySummary {
            library,
            lx_sources,
            applied_settings,
            ..
        } = summary;

        self.favorites.set(library.favorites);
        self.playlists.set(library.playlists);
        self.history.set(library.history);

        if applied_settings {
            if let Some(th) = theme {
                apply_theme_settings(th, &library.settings);
            }
            let saved_vol = library.settings.volume.clamp(0.0, 1.0);
            self.volume.set(saved_vol);
            tauri_bridge::audio_set_volume(saved_vol);

            self.play_mode
                .set(play_mode_from_str(&library.settings.play_mode));

            let saved_preset = if library.settings.eq_preset.is_empty() {
                "flat".to_string()
            } else {
                library.settings.eq_preset.clone()
            };
            self.eq_preset.set(saved_preset.clone());
            if library.settings.eq_bands.len() == 10 {
                let mut arr = [0.0; 10];
                for (i, v) in library.settings.eq_bands.iter().take(10).enumerate() {
                    arr[i] = v.clamp(-12.0, 12.0);
                }
                self.eq_bands.set(arr);
                tauri_bridge::audio_set_eq_bands(&arr);
            } else if saved_preset != "flat" {
                let arr = tauri_bridge::audio_set_eq_preset(&saved_preset);
                self.eq_bands.set(arr);
            }
        }

        let active_ids = library.settings.effective_lx_source_ids();
        self.settings.set(library.settings);
        self.lx_sources.set(lx_sources);

        if reload_lx_runtimes {
            let loaded_ids: Vec<String> = self
                .lx_runtimes
                .with_untracked(|m| m.keys().cloned().collect());
            for old_id in loaded_ids {
                tauri_bridge::lx_runtime_unload_source(&old_id);
            }
            self.lx_runtimes.update(|m| m.clear());
            if !active_ids.is_empty() {
                self.sync_lx_sources(active_ids, false).await;
            } else {
                self.recompute_lx_summary();
            }
        } else if !active_ids.is_empty() {
            self.sync_lx_sources(active_ids, false).await;
        }

        self.refresh_cache_stats();
    }

    fn init_ipc_event_listeners(self) {
        let theme = use_context::<Theme>();
        tauri_bridge::listen_tauri_event("library-updated", move |_| {
            let th_opt = theme;
            spawn_local(async move {
                if let Ok(lib) = tauri_bridge::library_load().await {
                    self.favorites.set(lib.favorites);
                    self.playlists.set(lib.playlists);
                    self.history.set(lib.history);
                    if let Some(th) = th_opt {
                        apply_theme_settings(th, &lib.settings);
                    }
                    self.settings.set(lib.settings);
                }
                if let Ok(sources) = tauri_bridge::lx_sources_list().await {
                    self.lx_sources.set(sources);
                }
                self.refresh_cache_stats();
            });
        });

        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct AudioOutputLostPayload {
            #[serde(default)]
            #[allow(dead_code)]
            device_id: String,
            #[serde(default)]
            reason: String,
        }

        // 耳机拔掉 / 蓝牙断联：系统默认输出设备消失时自动暂停，避免突然外放
        tauri_bridge::listen_tauri_event("audio-output-lost", move |payload| {
            let info =
                serde_wasm_bindgen::from_value::<AudioOutputLostPayload>(payload).ok();
            let reason = info
                .as_ref()
                .map(|i| i.reason.clone())
                .filter(|r| !r.is_empty())
                .unwrap_or_else(|| "removed".to_string());
            if !self.playing.get_untracked() {
                return;
            }
            tauri_bridge::audio_pause();
            self.playing.set(false);
            let msg = if reason == "no-output" {
                "检测到系统已无可用音频输出设备，已自动暂停播放"
            } else {
                "耳机 / 蓝牙设备已断开，已自动暂停播放"
            };
            toast_with(msg, Tone::Warning, None);
        });

        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct PlayerControlPayload {
            action: String,
            #[serde(default)]
            playlist_id: Option<String>,
            #[serde(default)]
            index: Option<usize>,
        }

        tauri_bridge::listen_tauri_event("player-control", move |payload| {
            let Ok(ctrl) = serde_wasm_bindgen::from_value::<PlayerControlPayload>(payload) else {
                return;
            };
            match ctrl.action.trim().to_ascii_lowercase().as_str() {
                "play" => {
                    if !self.playing.get_untracked() {
                        self.toggle_play();
                    }
                }
                "pause" => {
                    if self.playing.get_untracked() {
                        self.toggle_play();
                    }
                }
                "toggle" => self.toggle_play(),
                "next" => self.play_next(),
                "prev" => self.play_prev(),
                "play_playlist" => {
                    if let Some(pid) = ctrl.playlist_id {
                        let start_idx = ctrl.index.unwrap_or(0);
                        let tracks_opt = self.playlists.with_untracked(|pls| {
                            pls.iter().find(|p| p.id == pid).map(|p| p.tracks.clone())
                        });
                        if let Some(tracks) = tracks_opt {
                            self.play_tracks(tracks, start_idx);
                        } else {
                            spawn_local(async move {
                                if let Ok(lib) = tauri_bridge::library_load().await {
                                    self.favorites.set(lib.favorites);
                                    self.playlists.set(lib.playlists.clone());
                                    if let Some(pl) = lib.playlists.into_iter().find(|p| p.id == pid) {
                                        self.play_tracks(pl.tracks, start_idx);
                                    }
                                }
                            });
                        }
                    }
                }
                _ => {}
            }
        });
    }

    fn init_player_status_reporter(self) {
        Effect::new(move |_| {
            let current_track = self.current_track.get();
            let playing = self.playing.get();
            let queue_length = self.queue.with(|q| q.len());
            let queue_index = self.queue_index.get();
            let duration_ms = self.duration_ms.get();
            let play_mode = play_mode_to_str(self.play_mode.get()).to_string();
            let position_ms = self.current_ms.get_untracked();

            let status = PlayerRuntimeStatus {
                playing,
                current_track,
                position_ms,
                duration_ms,
                queue_length,
                queue_index,
                play_mode,
                updated_at: 0,
            };
            spawn_local(async move {
                let _ = tauri_bridge::player_report_status(&status).await;
            });
        });
    }

    pub fn replace_library_track(self, old_track: &Track, new_track: Track) {
        let old_id = old_track.id.clone();
        let old_source = old_track.source.clone();
        spawn_local(async move {
            match tauri_bridge::library_replace_track(&old_id, &old_source, &new_track).await {
                Ok(lib) => {
                    self.favorites.set(lib.favorites);
                    self.playlists.set(lib.playlists);
                    self.cache_library_tracks_in_background(vec![new_track.clone()]);
                    self.refresh_cache_stats();
                    toast_with(
                        format!("已将曲目换绑至「{}」平台版本", source_label(&new_track.source)),
                        Tone::Success,
                        None,
                    );
                }
                Err(e) => {
                    toast_with(format!("替换曲目失败：{e}"), Tone::Danger, None);
                }
            }
        });
    }

    pub fn play_tracks_shuffled(self, mut tracks: Vec<Track>) {
        if tracks.is_empty() {
            return;
        }
        let len = tracks.len();
        for i in (1..len).rev() {
            let j = (js_sys::Math::random() * ((i + 1) as f64)).floor() as usize;
            let j = j.min(i);
            tracks.swap(i, j);
        }
        self.queue.set(tracks);
        self.shuffle_history.set(Vec::new());
        self.play_at_index(0);
    }

    pub fn add_tracks_to_queue(self, tracks: Vec<Track>) {
        if tracks.is_empty() {
            return;
        }
        let mut added = 0usize;
        let mut skipped = 0usize;
        self.queue.update(|q| {
            let mut seen: HashSet<String> = q.iter().map(|t| t.key()).collect();
            for track in tracks {
                if seen.insert(track.key()) {
                    q.push(track);
                    added += 1;
                } else {
                    skipped += 1;
                }
            }
        });
        if added == 0 {
            toast("曲目均已在播放队列中");
        } else if skipped == 0 {
            toast_with(format!("已将 {added} 首曲目加入播放队列"), Tone::Success, None);
        } else {
            toast_with(
                format!("已加入 {added} 首曲目到播放队列（{skipped} 首已在队列中）"),
                Tone::Success,
                None,
            );
        }
    }

    pub fn toggle_pin_playlist(self, playlist_id: String) {
        let Some(target) = self
            .playlists
            .with_untracked(|all| all.iter().find(|p| p.id == playlist_id).cloned())
        else {
            return;
        };
        let next_pinned = !target.pinned;
        spawn_local(async move {
            match tauri_bridge::library_update_playlist(
                &target.id,
                &target.name,
                None,
                None,
                Some(next_pinned),
            )
            .await
            {
                Ok(updated) => {
                    let mut ordered_ids = Vec::new();
                    self.playlists.update(|all| {
                        if let Some(slot) = all.iter_mut().find(|p| p.id == updated.id) {
                            *slot = updated.clone();
                        }
                        all.sort_by_key(|p| !p.pinned);
                        ordered_ids = all.iter().map(|p| p.id.clone()).collect();
                    });
                    let _ = tauri_bridge::library_reorder_playlists(&ordered_ids).await;
                    let msg = if next_pinned {
                        format!("已置顶歌单「{}」", updated.name)
                    } else {
                        format!("已取消置顶「{}」", updated.name)
                    };
                    toast_with(msg, Tone::Success, None);
                }
                Err(e) => {
                    toast_with(format!("操作失败：{e}"), Tone::Danger, None);
                }
            }
        });
    }

    pub fn move_playlist_order(self, playlist_id: String, delta: isize) {
        let mut new_ids: Option<Vec<String>> = None;
        self.playlists.update(|all| {
            let Some(pos) = all.iter().position(|p| p.id == playlist_id) else {
                return;
            };
            let target_pos = (pos as isize + delta).clamp(0, all.len().saturating_sub(1) as isize) as usize;
            if target_pos == pos {
                return;
            }
            all.swap(pos, target_pos);
            new_ids = Some(all.iter().map(|p| p.id.clone()).collect());
        });
        if let Some(ids) = new_ids {
            spawn_local(async move {
                if let Ok(reordered) = tauri_bridge::library_reorder_playlists(&ids).await {
                    self.playlists.set(reordered);
                }
            });
        }
    }

    pub fn duplicate_playlist(self, playlist_id: String) {
        spawn_local(async move {
            match tauri_bridge::library_duplicate_playlist(&playlist_id, None).await {
                Ok(dup) => {
                    let dup_id = dup.id.clone();
                    let dup_name = dup.name.clone();
                    self.playlists.update(|all| {
                        if let Some(pos) = all.iter().position(|p| p.id == playlist_id) {
                            all.insert(pos + 1, dup);
                        } else {
                            all.push(dup);
                        }
                    });
                    self.selected_playlist_id.set(Some(dup_id));
                    toast_with(format!("已复制歌单「{dup_name}」"), Tone::Success, None);
                }
                Err(e) => {
                    toast_with(format!("复制歌单失败：{e}"), Tone::Danger, None);
                }
            }
        });
    }

    pub fn dedup_playlist(self, playlist_id: String) {
        let before = self
            .playlists
            .with_untracked(|all| {
                all.iter()
                    .find(|p| p.id == playlist_id)
                    .map(|p| p.tracks.len())
            })
            .unwrap_or(0);
        spawn_local(async move {
            match tauri_bridge::library_dedup_playlist(&playlist_id).await {
                Ok(updated) => {
                    let removed = before.saturating_sub(updated.tracks.len());
                    self.playlists.update(|all| {
                        if let Some(slot) = all.iter_mut().find(|p| p.id == updated.id) {
                            *slot = updated;
                        }
                    });
                    if removed > 0 {
                        toast_with(
                            format!("已清理 {removed} 首重复曲目"),
                            Tone::Success,
                            None,
                        );
                    } else {
                        toast("当前歌单中没有重复曲目");
                    }
                }
                Err(e) => {
                    toast_with(format!("去重失败：{e}"), Tone::Danger, None);
                }
            }
        });
    }

    pub fn sort_playlist(self, playlist_id: String, sort_by: String, descending: bool, label: String) {
        spawn_local(async move {
            match tauri_bridge::library_sort_playlist(&playlist_id, &sort_by, descending).await {
                Ok(updated) => {
                    self.playlists.update(|all| {
                        if let Some(slot) = all.iter_mut().find(|p| p.id == updated.id) {
                            *slot = updated;
                        }
                    });
                    toast_with(format!("歌单已{label}"), Tone::Success, None);
                }
                Err(e) => {
                    toast_with(format!("排序失败：{e}"), Tone::Danger, None);
                }
            }
        });
    }

    pub fn move_playlist_track(self, playlist_id: String, track_key: String, direction: String) {
        spawn_local(async move {
            match tauri_bridge::library_move_playlist_track(&playlist_id, &track_key, &direction)
                .await
            {
                Ok(updated) => {
                    self.playlists.update(|all| {
                        if let Some(slot) = all.iter_mut().find(|p| p.id == updated.id) {
                            *slot = updated;
                        }
                    });
                }
                Err(e) => {
                    toast_with(format!("移动曲目失败：{e}"), Tone::Danger, None);
                }
            }
        });
    }
}

/// 计入一次播放所需的「有效收听时长」：取歌曲时长的一半，并限制在 10s ~ 30s。
/// 时长未知时按 30s 处理，避免短音频被误判为一次完整播放。
pub fn play_count_threshold(duration_ms: u64) -> u64 {
    if duration_ms == 0 {
        return 30_000;
    }
    (duration_ms / 2).clamp(10_000, 30_000)
}

pub fn play_mode_to_str(mode: PlayMode) -> &'static str {
    match mode {
        PlayMode::Sequential => "sequential",
        PlayMode::LoopList => "loop_list",
        PlayMode::LoopOne => "loop_one",
        PlayMode::Shuffle => "shuffle",
    }
}

pub fn play_mode_from_str(raw: &str) -> PlayMode {
    match raw.trim().to_ascii_lowercase().as_str() {
        "sequential" => PlayMode::Sequential,
        "loop_one" | "loopone" => PlayMode::LoopOne,
        "shuffle" => PlayMode::Shuffle,
        _ => PlayMode::LoopList,
    }
}

pub fn apply_theme_settings(theme: Theme, settings: &AppSettings) {
    let mode = match settings.theme_mode.as_str() {
        "light" => ThemeMode::Light,
        "dark" => ThemeMode::Dark,
        _ => ThemeMode::System,
    };
    theme.set_mode(mode);
    theme.set_accent(normalize_accent_static(&settings.accent_color));
    if let Some(root) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
    {
        let nav_bg = if settings.nav_bg_style == "neutral" {
            "neutral"
        } else {
            "accent"
        };
        let _ = root.set_attribute("data-nav-bg", nav_bg);
        let win_controls = if settings.window_controls_style == "windows" {
            "windows"
        } else {
            "traffic_lights"
        };
        let _ = root.set_attribute("data-window-controls", win_controls);
    }
}
