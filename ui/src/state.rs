use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use glass_design::prelude::*;
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;

use crate::tauri_bridge::{self, AudioCallbacks};
use crate::types::{
    format_duration, parse_lrc, source_label, AppPage, AppSettings, CacheStats, LxInitResult,
    LxSourceMeta, Track, UpdateInfo, UserPlaylist,
};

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
    for &(_, hex) in ACCENT_PRESETS {
        if raw.eq_ignore_ascii_case(hex) {
            return hex;
        }
    }
    match raw.to_ascii_lowercase().as_str() {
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

#[derive(Clone, Copy)]
pub struct PlayerState {
    pub active_page: RwSignal<AppPage>,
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
    pub history: RwSignal<Vec<Track>>,
    pub settings: RwSignal<AppSettings>,

    pub lx_sources: RwSignal<Vec<LxSourceMeta>>,
    pub lx_supported_sources: RwSignal<Vec<String>>,
    pub lx_active_info: RwSignal<Option<LxInitResult>>,

    pub eq_bands: RwSignal<[f64; 10]>,
    pub eq_preset: RwSignal<String>,

    pub queue_open: RwSignal<bool>,
    pub now_playing_open: RwSignal<bool>,
    /// 沉浸播放器抽屉拖拽进度（None = 非拖拽态；Some(0.0..=1.0) = 跟手拖拽中，0 收起 / 1 展开）
    pub now_playing_drag_p: RwSignal<Option<f64>>,
    pub eq_open: RwSignal<bool>,
    pub playlist_picker_track: RwSignal<Option<Track>>,

    pub search_query: RwSignal<String>,
    pub search_trigger: RwSignal<u64>,
    pub active_quality_label: RwSignal<Option<String>>,
    pub active_source_id: RwSignal<Option<String>>,
    pub current_is_cached: RwSignal<bool>,
    pub cached_keys: RwSignal<HashSet<String>>,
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
            history: RwSignal::new(Vec::new()),
            settings: RwSignal::new(AppSettings::default()),

            lx_sources: RwSignal::new(Vec::new()),
            lx_supported_sources: RwSignal::new(Vec::new()),
            lx_active_info: RwSignal::new(None),

            eq_bands: RwSignal::new([0.0; 10]),
            eq_preset: RwSignal::new("flat".to_string()),

            queue_open: RwSignal::new(false),
            now_playing_open: RwSignal::new(false),
            now_playing_drag_p: RwSignal::new(None),
            eq_open: RwSignal::new(false),
            playlist_picker_track: RwSignal::new(None),

            search_query: RwSignal::new(String::new()),
            search_trigger: RwSignal::new(0),
            active_quality_label: RwSignal::new(None),
            active_source_id: RwSignal::new(None),
            current_is_cached: RwSignal::new(false),
            cached_keys: RwSignal::new(HashSet::new()),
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
        state.load_initial_data();
        state
    }

    pub fn use_state() -> Self {
        expect_context::<Self>()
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

                let active_lx = lib.settings.active_lx_source_id.clone();
                self.settings.set(lib.settings);
                if let Some(lx_id) = active_lx {
                    self.activate_lx_source_silent(Some(lx_id)).await;
                }
            }
            if let Ok(sources) = tauri_bridge::lx_sources_list().await {
                self.lx_sources.set(sources);
            }
            if let Ok(ver) = tauri_bridge::update_get_version().await {
                if !ver.is_empty() {
                    self.app_version.set(ver);
                }
            }
            self.refresh_cache_stats();
            self.check_update(true);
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
        let favs = self.favorites.get();
        tracks
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let key = t.key();
                let liked = favs.iter().any(|f| f.key() == key);
                let quality_label = t.qualities.last().cloned();
                TrackItem {
                    id: key,
                    index: i + 1,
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
        if let Some(actual) = self.active_source_id.get() {
            if !actual.is_empty() && !actual.eq_ignore_ascii_case(track_source) {
                return format!("{base} · {}音源", source_label(&actual));
            }
        }
        base.to_string()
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
        let track = self.queue.with_untracked(|q| q.get(idx).cloned());
        let Some(track) = track else { return };

        if self.current_track.get_untracked().as_ref().map(|t| t.key()) == Some(track.key())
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
        self.current_is_cached.set(false);
        self.active_source_id.set(Some(track.source.clone()));
        self.lyrics.set(Vec::new());
        self.active_lyric_idx.set(None);

        let quality = self.settings.get_untracked().quality;
        let supported_lx_list = self.lx_supported_sources.get_untracked();
        let lx_supports = supported_lx_list.iter().any(|src| src == &track.source);
        let has_lx = self
            .lx_active_info
            .with_untracked(|info| info.as_ref().is_some_and(|i| i.ok));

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
        spawn_local(async move {
            let lyric_res = match tauri_bridge::cache_lookup_lyric(&lyric_track).await {
                Ok(Some(cached)) if !cached.lyric.trim().is_empty() => Ok(cached),
                _ => {
                    if has_lx && lx_supports {
                        match tauri_bridge::lx_runtime_request_lyric(
                            &lyric_track.source,
                            &lyric_track,
                        )
                        .await
                        {
                            Ok(data) if !data.lyric.trim().is_empty() => {
                                let _ = tauri_bridge::cache_save_lyric(&lyric_track, &data).await;
                                Ok(data)
                            }
                            _ => tauri_bridge::music_get_lyric(&lyric_track).await,
                        }
                    } else {
                        tauri_bridge::music_get_lyric(&lyric_track).await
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
        // 1. Disk audio cache first (instant, zero re-parsing for both built-in & LX tracks!)
        // 2. LX custom source (if active & supported), with cross-source LX fallback across verified candidates
        // 3. Built-in music engine (also auto-caches in background)
        spawn_local(async move {
            let mut resolved_url: Option<String> = None;
            let mut resolved_quality = quality.clone();
            let mut resolved_source = track.source.clone();
            let mut from_cache = false;
            let mut from_lx = false;

            if track.source != "local" {
                if let Ok(Some(cached_info)) =
                    tauri_bridge::cache_lookup_audio(&track, Some(&quality)).await
                {
                    resolved_quality = cached_info.quality;
                    resolved_source = cached_info.source;
                    resolved_url = Some(cached_info.proxy_url);
                    from_cache = true;
                }
            }

            if resolved_url.is_none() && has_lx && track.source != "local" {
                // 2a. Try active LX custom source on native track platform and verify stream playability
                if lx_supports {
                    if let Ok(lx_res) =
                        tauri_bridge::lx_runtime_request_music_url(&track.source, &track, &quality)
                            .await
                    {
                        let probe_ok = tauri_bridge::audio_probe_url(&lx_res.url, None)
                            .await
                            .map(|p| p.ok)
                            .unwrap_or(false);
                        if probe_ok {
                            if let Ok(proxied) = tauri_bridge::audio_proxy_register(
                                &lx_res.url,
                                None,
                                Some(&track),
                                Some(&lx_res.quality),
                                Some(&track.source),
                            )
                            .await
                            {
                                resolved_url = Some(proxied);
                            } else {
                                resolved_url = Some(lx_res.url);
                            }
                            resolved_quality = lx_res.quality;
                            resolved_source = track.source.clone();
                            from_lx = true;
                        }
                    }
                }

                // 2b. If native platform failed or returned an unplayable link, try strictly-verified
                //     cross-source candidates via the active LX custom source!
                if resolved_url.is_none() && !supported_lx_list.is_empty() {
                    if let Ok(candidates) = tauri_bridge::music_find_fallback_candidates(&track).await {
                        for cand in candidates {
                            if !supported_lx_list.iter().any(|s| s == &cand.source) {
                                continue;
                            }
                            if let Ok(lx_res) = tauri_bridge::lx_runtime_request_music_url(
                                &cand.source,
                                &cand,
                                &quality,
                            )
                            .await
                            {
                                let probe_ok = tauri_bridge::audio_probe_url(&lx_res.url, None)
                                    .await
                                    .map(|p| p.ok)
                                    .unwrap_or(false);
                                if !probe_ok {
                                    continue;
                                }
                                if let Ok(proxied) = tauri_bridge::audio_proxy_register(
                                    &lx_res.url,
                                    None,
                                    Some(&track),
                                    Some(&lx_res.quality),
                                    Some(&cand.source),
                                )
                                .await
                                {
                                    resolved_url = Some(proxied);
                                } else {
                                    resolved_url = Some(lx_res.url);
                                }
                                resolved_quality = lx_res.quality;
                                resolved_source = cand.source.clone();
                                from_lx = true;
                                if track.cover_url.is_none() && cand.cover_url.is_some() {
                                    if self.play_generation.get_untracked() == gen {
                                        self.current_track.update(|cur| {
                                            if let Some(t) = cur {
                                                if t.cover_url.is_none() {
                                                    t.cover_url = cand.cover_url.clone();
                                                }
                                            }
                                        });
                                    }
                                }
                                break;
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
                self.current_is_cached.set(from_cache);
                if let Err(err) = tauri_bridge::audio_load_and_play(&url, &track).await {
                    // If a cached file or custom LX source stream failed to decode/play,
                    // automatically fall back to the built-in music engine once.
                    if (from_cache || from_lx) && self.play_generation.get_untracked() == gen {
                        if from_cache {
                            let _ = tauri_bridge::cache_invalidate_track(&track).await;
                            self.current_is_cached.set(false);
                        }
                        if let Ok(info) = tauri_bridge::music_get_url(&track, Some(&quality)).await {
                            let retry_url = if info.proxy_url.is_empty() {
                                info.url
                            } else {
                                info.proxy_url
                            };
                            self.active_quality_label.set(Some(info.quality));
                            self.active_source_id.set(Some(info.source));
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
                        s.insert(key);
                    });
                } else if self.settings.get_untracked().cache_enabled && track.source != "local" {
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
        let lx_supports = self
            .lx_supported_sources
            .with_untracked(|s| s.iter().any(|src| src == &track.source));
        let has_lx = self
            .lx_active_info
            .with_untracked(|info| info.as_ref().is_some_and(|i| i.ok));

        spawn_local(async move {
            let mut lx_url: Option<String> = None;
            let mut target_quality = quality.clone();
            if has_lx && lx_supports {
                if let Ok(res) =
                    tauri_bridge::lx_runtime_request_music_url(&track.source, &track, &quality)
                        .await
                {
                    let probe_ok = tauri_bridge::audio_probe_url(&res.url, None)
                        .await
                        .map(|p| p.ok)
                        .unwrap_or(false);
                    if probe_ok {
                        lx_url = Some(res.url);
                        target_quality = res.quality;
                    }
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

    fn handle_track_ended(self) {
        let mode = self.play_mode.get_untracked();
        let len = self.queue.with_untracked(|q| q.len());
        if len == 0 {
            return;
        }
        let cur = self.queue_index.get_untracked().unwrap_or(0);
        match mode {
            PlayMode::LoopOne => {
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
        self.play_at_index(next);
    }

    pub fn play_prev(self) {
        let len = self.queue.with_untracked(|q| q.len());
        if len == 0 {
            return;
        }
        let cur = self.queue_index.get_untracked().unwrap_or(0);
        let prev = if cur == 0 { len - 1 } else { cur - 1 };
        self.play_at_index(prev);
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
        toast(format!("播放模式：{}", next.label()));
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
    }

    pub fn download_track(self, track: Track) {
        let q = self.settings.get_untracked().quality;
        let supported_lx = self.lx_supported_sources.get_untracked();
        let has_lx = self
            .lx_active_info
            .with_untracked(|info| info.as_ref().is_some_and(|i| i.ok));

        toast(format!("开始下载：{}", track.name));
        spawn_local(async move {
            let mut lx_stream_url: Option<String> = None;
            let mut download_quality = q.clone();
            if has_lx && track.source != "local" {
                if supported_lx.iter().any(|s| s == &track.source) {
                    if let Ok(res) =
                        tauri_bridge::lx_runtime_request_music_url(&track.source, &track, &q).await
                    {
                        if tauri_bridge::audio_probe_url(&res.url, None)
                            .await
                            .map(|p| p.ok)
                            .unwrap_or(false)
                        {
                            lx_stream_url = Some(res.url);
                            download_quality = res.quality;
                        }
                    }
                }
                if lx_stream_url.is_none() && !supported_lx.is_empty() {
                    if let Ok(candidates) = tauri_bridge::music_find_fallback_candidates(&track).await {
                        for cand in candidates {
                            if !supported_lx.iter().any(|s| s == &cand.source) {
                                continue;
                            }
                            if let Ok(res) = tauri_bridge::lx_runtime_request_music_url(&cand.source, &cand, &q).await {
                                if tauri_bridge::audio_probe_url(&res.url, None)
                                    .await
                                    .map(|p| p.ok)
                                    .unwrap_or(false)
                                {
                                    lx_stream_url = Some(res.url);
                                    download_quality = res.quality;
                                    break;
                                }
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

    pub fn activate_lx_source(self, id: Option<String>) {
        spawn_local(async move {
            self.activate_lx_source_silent(id).await;
        });
    }

    async fn activate_lx_source_silent(self, id: Option<String>) {
        match id {
            None => {
                tauri_bridge::lx_runtime_unload();
                self.lx_supported_sources.set(Vec::new());
                self.lx_active_info.set(None);
                let _ = tauri_bridge::lx_source_set_active(None).await;
                self.settings.update(|s| s.active_lx_source_id = None);
            }
            Some(source_id) => {
                match tauri_bridge::lx_source_get_script(&source_id).await {
                    Ok(script) => {
                        match tauri_bridge::lx_runtime_load_script(&source_id, &script).await {
                            Ok(res) => {
                                let keys: Vec<String> = res.sources.keys().cloned().collect();
                                let ok = res.ok;
                                let err = res.error.clone();
                                if ok {
                                    self.lx_supported_sources.set(keys);
                                    self.lx_active_info.set(Some(res));
                                    let _ = tauri_bridge::lx_source_set_active(Some(&source_id))
                                        .await;
                                    self.settings
                                        .update(|s| s.active_lx_source_id = Some(source_id));
                                    toast_with("自定义音源已激活", Tone::Success, None);
                                } else {
                                    self.lx_supported_sources.set(Vec::new());
                                    self.lx_active_info.set(Some(res));
                                    let _ = tauri_bridge::lx_source_set_active(None).await;
                                    self.settings.update(|s| s.active_lx_source_id = None);
                                    toast_with(
                                        format!(
                                            "音源加载未就绪：{}",
                                            err.unwrap_or_else(|| "未知错误".into())
                                        ),
                                        Tone::Warning,
                                        None,
                                    );
                                }
                            }
                            Err(e) => {
                                self.lx_supported_sources.set(Vec::new());
                                self.lx_active_info.set(None);
                                let _ = tauri_bridge::lx_source_set_active(None).await;
                                self.settings.update(|s| s.active_lx_source_id = None);
                                toast_with(format!("音源运行失败：{e}"), Tone::Danger, None);
                            }
                        }
                    }
                    Err(e) => {
                        toast_with(format!("读取音源脚本失败：{e}"), Tone::Danger, None);
                    }
                }
            }
        }
    }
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
}
