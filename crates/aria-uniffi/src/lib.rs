use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use aria_core::audio_proxy::AudioProxy;
use aria_core::backup;
use aria_core::cache::{make_track_key, CacheManager};
use aria_core::http_utils;
use aria_core::local_music;
use aria_core::models::{
    AppSettings, AudioProbeResult, BackupApplySummary, BackupImportMode, BackupInspectResult,
    BackupScopeSelection, CacheStats, ChartInfo, DownloadRecord, LibraryState, LxSourceMeta,
    LyricData, PlaylistDetail, PlaylistSummary, ProxyHttpRequest, ProxyHttpResponse, SearchResult,
    StreamInfo, Track, TrackPlayStat, UserPlaylist, WebDavConfig, WebDavDownloadResult,
    WebDavTestResult, WebDavUploadResult,
};
use aria_core::sources::MusicEngine;
use aria_core::storage::Storage;

uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum AriaError {
    #[error("{msg}")]
    Message { msg: String },
}

impl From<String> for AriaError {
    fn from(msg: String) -> Self {
        Self::Message { msg }
    }
}

fn err(s: impl Into<String>) -> AriaError {
    AriaError::Message { msg: s.into() }
}

// MARK: - FFI Records

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiTrack {
    pub id: String,
    pub source: String,
    pub name: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub cover_url: Option<String>,
    pub qualities: Vec<String>,
    pub extra_json: String,
}

impl From<Track> for FfiTrack {
    fn from(t: Track) -> Self {
        Self {
            id: t.id,
            source: t.source,
            name: t.name,
            artist: t.artist,
            album: t.album,
            duration_ms: t.duration_ms,
            cover_url: t.cover_url,
            qualities: t.qualities,
            extra_json: serde_json::to_string(&t.extra).unwrap_or_else(|_| "{}".to_string()),
        }
    }
}

impl From<FfiTrack> for Track {
    fn from(t: FfiTrack) -> Self {
        let extra = serde_json::from_str(&t.extra_json).unwrap_or(serde_json::json!({}));
        Self {
            id: t.id,
            source: t.source,
            name: t.name,
            artist: t.artist,
            album: t.album,
            duration_ms: t.duration_ms,
            cover_url: t.cover_url,
            qualities: t.qualities,
            extra,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiSearchResult {
    pub tracks: Vec<FfiTrack>,
    pub total: u32,
    pub page: u32,
    pub limit: u32,
    pub source: String,
}

impl From<SearchResult> for FfiSearchResult {
    fn from(r: SearchResult) -> Self {
        Self {
            tracks: r.tracks.into_iter().map(Into::into).collect(),
            total: r.total,
            page: r.page,
            limit: r.limit,
            source: r.source,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiChartInfo {
    pub id: String,
    pub source: String,
    pub name: String,
    pub description: String,
    pub cover_url: Option<String>,
    pub update_freq: String,
}

impl From<ChartInfo> for FfiChartInfo {
    fn from(c: ChartInfo) -> Self {
        Self {
            id: c.id,
            source: c.source,
            name: c.name,
            description: c.description,
            cover_url: c.cover_url,
            update_freq: c.update_freq,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiPlaylistSummary {
    pub id: String,
    pub source: String,
    pub name: String,
    pub creator: String,
    pub cover_url: Option<String>,
    pub play_count: u64,
    pub track_count: u32,
}

impl From<PlaylistSummary> for FfiPlaylistSummary {
    fn from(s: PlaylistSummary) -> Self {
        Self {
            id: s.id,
            source: s.source,
            name: s.name,
            creator: s.creator,
            cover_url: s.cover_url,
            play_count: s.play_count,
            track_count: s.track_count,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiPlaylistDetail {
    pub summary: FfiPlaylistSummary,
    pub tracks: Vec<FfiTrack>,
}

impl From<PlaylistDetail> for FfiPlaylistDetail {
    fn from(d: PlaylistDetail) -> Self {
        Self {
            summary: d.summary.into(),
            tracks: d.tracks.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiStreamInfo {
    pub url: String,
    pub proxy_url: String,
    pub quality: String,
    pub source: String,
    pub headers: HashMap<String, String>,
    pub cached: bool,
    pub cache_kind: Option<String>,
}

impl From<StreamInfo> for FfiStreamInfo {
    fn from(s: StreamInfo) -> Self {
        Self {
            url: s.url,
            proxy_url: s.proxy_url,
            quality: s.quality,
            source: s.source,
            headers: s.headers,
            cached: s.cached,
            cache_kind: s.cache_kind,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiLyricData {
    pub lyric: String,
    pub tlyric: Option<String>,
    pub rlyric: Option<String>,
}

impl From<LyricData> for FfiLyricData {
    fn from(l: LyricData) -> Self {
        Self {
            lyric: l.lyric,
            tlyric: l.tlyric,
            rlyric: l.rlyric,
        }
    }
}

impl From<FfiLyricData> for LyricData {
    fn from(l: FfiLyricData) -> Self {
        Self {
            lyric: l.lyric,
            tlyric: l.tlyric,
            rlyric: l.rlyric,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiUserPlaylist {
    pub id: String,
    pub name: String,
    pub created_at: u64,
    pub updated_at: u64,
    pub description: String,
    pub cover_url: Option<String>,
    pub pinned: bool,
    pub tracks: Vec<FfiTrack>,
}

impl From<UserPlaylist> for FfiUserPlaylist {
    fn from(p: UserPlaylist) -> Self {
        Self {
            id: p.id,
            name: p.name,
            created_at: p.created_at,
            updated_at: p.updated_at,
            description: p.description,
            cover_url: p.cover_url,
            pinned: p.pinned,
            tracks: p.tracks.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiAppSettings {
    pub default_source: String,
    pub quality: String,
    pub theme_mode: String,
    pub accent_color: String,
    pub show_translation: bool,
    pub download_dir: String,
    pub local_folders: Vec<String>,
    pub active_lx_source_id: Option<String>,
    pub active_lx_source_ids: Option<Vec<String>>,
    pub protect_favorite_cache: bool,
    pub library_download_cache_enabled: bool,
    pub favorites_sort: String,
    pub page_size: u32,
    pub cache_enabled: bool,
    pub cache_max_mb: u64,
    pub prefetch_next: bool,
    pub volume: f64,
    pub play_mode: String,
    pub eq_preset: String,
    pub eq_bands: Vec<f64>,
    pub lyric_font_size: f64,
    pub lyric_line_gap: f64,
    pub lyric_blur_strength: f64,
    pub lyric_align: String,
    pub lyric_anchor_offset: f64,
    pub lyric_active_scale: f64,
    pub lyric_dim_strength: f64,
    pub nav_bg_style: String,
    pub np_bg_flow: bool,
    pub np_bg_effect: String,
    pub np_bg_intensity: f64,
    pub np_bg_speed: f64,
    pub np_cover_mode: String,
    pub webdav_url: String,
    pub webdav_username: String,
    pub webdav_password: String,
    pub webdav_remote_path: String,
    pub webdav_last_sync_at: Option<u64>,
}

impl From<AppSettings> for FfiAppSettings {
    fn from(s: AppSettings) -> Self {
        Self {
            default_source: s.default_source,
            quality: s.quality,
            theme_mode: s.theme_mode,
            accent_color: s.accent_color,
            show_translation: s.show_translation,
            download_dir: s.download_dir,
            local_folders: s.local_folders,
            active_lx_source_id: s.active_lx_source_id,
            active_lx_source_ids: s.active_lx_source_ids,
            protect_favorite_cache: s.protect_favorite_cache,
            library_download_cache_enabled: s.library_download_cache_enabled,
            favorites_sort: s.favorites_sort,
            page_size: s.page_size,
            cache_enabled: s.cache_enabled,
            cache_max_mb: s.cache_max_mb,
            prefetch_next: s.prefetch_next,
            volume: s.volume,
            play_mode: s.play_mode,
            eq_preset: s.eq_preset,
            eq_bands: s.eq_bands,
            lyric_font_size: s.lyric_font_size,
            lyric_line_gap: s.lyric_line_gap,
            lyric_blur_strength: s.lyric_blur_strength,
            lyric_align: s.lyric_align,
            lyric_anchor_offset: s.lyric_anchor_offset,
            lyric_active_scale: s.lyric_active_scale,
            lyric_dim_strength: s.lyric_dim_strength,
            nav_bg_style: s.nav_bg_style,
            np_bg_flow: s.np_bg_flow,
            np_bg_effect: s.np_bg_effect,
            np_bg_intensity: s.np_bg_intensity,
            np_bg_speed: s.np_bg_speed,
            np_cover_mode: s.np_cover_mode,
            webdav_url: s.webdav_url,
            webdav_username: s.webdav_username,
            webdav_password: s.webdav_password,
            webdav_remote_path: s.webdav_remote_path,
            webdav_last_sync_at: s.webdav_last_sync_at,
        }
    }
}

impl From<FfiAppSettings> for AppSettings {
    fn from(s: FfiAppSettings) -> Self {
        Self {
            default_source: s.default_source,
            quality: s.quality,
            theme_mode: s.theme_mode,
            accent_color: s.accent_color,
            show_translation: s.show_translation,
            download_dir: s.download_dir,
            cache_dir: String::new(),
            local_folders: s.local_folders,
            active_lx_source_id: s.active_lx_source_id,
            active_lx_source_ids: s.active_lx_source_ids,
            protect_favorite_cache: s.protect_favorite_cache,
            library_download_cache_enabled: s.library_download_cache_enabled,
            favorites_sort: s.favorites_sort,
            page_size: s.page_size,
            cache_enabled: s.cache_enabled,
            cache_max_mb: s.cache_max_mb,
            prefetch_next: s.prefetch_next,
            volume: s.volume,
            play_mode: s.play_mode,
            eq_preset: s.eq_preset,
            eq_bands: s.eq_bands,
            lyric_font_size: s.lyric_font_size,
            lyric_line_gap: s.lyric_line_gap,
            lyric_blur_strength: s.lyric_blur_strength,
            lyric_align: s.lyric_align,
            lyric_anchor_offset: s.lyric_anchor_offset,
            lyric_active_scale: s.lyric_active_scale,
            lyric_dim_strength: s.lyric_dim_strength,
            nav_bg_style: s.nav_bg_style,
            window_controls_style: AppSettings::default().window_controls_style,
            np_bg_flow: s.np_bg_flow,
            np_bg_effect: s.np_bg_effect,
            np_bg_intensity: s.np_bg_intensity,
            np_bg_speed: s.np_bg_speed,
            np_cover_mode: s.np_cover_mode,
            webdav_url: s.webdav_url,
            webdav_username: s.webdav_username,
            webdav_password: s.webdav_password,
            webdav_remote_path: s.webdav_remote_path,
            webdav_last_sync_at: s.webdav_last_sync_at,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiLibraryState {
    pub favorites: Vec<FfiTrack>,
    pub playlists: Vec<FfiUserPlaylist>,
    pub history: Vec<FfiTrack>,
    pub settings: FfiAppSettings,
}

impl From<LibraryState> for FfiLibraryState {
    fn from(l: LibraryState) -> Self {
        Self {
            favorites: l.favorites.into_iter().map(Into::into).collect(),
            playlists: l.playlists.into_iter().map(Into::into).collect(),
            history: l.history.into_iter().map(Into::into).collect(),
            settings: l.settings.into(),
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiLxSourceMeta {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub homepage: String,
    pub origin_url: Option<String>,
    pub enabled: bool,
    pub created_at: u64,
}

impl From<LxSourceMeta> for FfiLxSourceMeta {
    fn from(m: LxSourceMeta) -> Self {
        Self {
            id: m.id,
            name: m.name,
            version: m.version,
            author: m.author,
            description: m.description,
            homepage: m.homepage,
            origin_url: m.origin_url,
            enabled: m.enabled,
            created_at: m.created_at,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiProxyHttpRequest {
    pub url: String,
    pub method: Option<String>,
    pub headers: Option<HashMap<String, String>>,
    pub body: Option<String>,
    pub timeout_ms: Option<u64>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiProxyHttpResponse {
    pub status_code: u16,
    pub headers: HashMap<String, String>,
    pub set_cookies: Vec<String>,
    pub body: String,
    pub is_base64: bool,
}

impl From<ProxyHttpResponse> for FfiProxyHttpResponse {
    fn from(r: ProxyHttpResponse) -> Self {
        Self {
            status_code: r.status_code,
            headers: r.headers,
            set_cookies: r.set_cookies,
            body: r.body,
            is_base64: r.is_base64,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiAudioProbeResult {
    pub ok: bool,
    pub status_code: u16,
    pub content_type: String,
    pub total_bytes: u64,
    pub error: Option<String>,
}

impl From<AudioProbeResult> for FfiAudioProbeResult {
    fn from(r: AudioProbeResult) -> Self {
        Self {
            ok: r.ok,
            status_code: r.status_code,
            content_type: r.content_type,
            total_bytes: r.total_bytes,
            error: r.error,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiDownloadRecord {
    pub id: String,
    pub track: FfiTrack,
    pub file_path: String,
    pub size_bytes: u64,
    pub quality: String,
    pub downloaded_at: u64,
}

impl From<DownloadRecord> for FfiDownloadRecord {
    fn from(d: DownloadRecord) -> Self {
        Self {
            id: d.id,
            track: d.track.into(),
            file_path: d.file_path,
            size_bytes: d.size_bytes,
            quality: d.quality,
            downloaded_at: d.downloaded_at,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiTrackPlayStat {
    pub track: FfiTrack,
    pub play_count: u64,
    pub last_played_at: u64,
    pub total_played_ms: u64,
}

impl From<TrackPlayStat> for FfiTrackPlayStat {
    fn from(s: TrackPlayStat) -> Self {
        Self {
            track: s.track.into(),
            play_count: s.play_count,
            last_played_at: s.last_played_at,
            total_played_ms: s.total_played_ms,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiCacheStats {
    pub audio_count: u64,
    pub audio_bytes: u64,
    pub lyric_count: u64,
    pub lyric_bytes: u64,
    pub api_entry_count: u64,
    pub total_bytes: u64,
    pub max_bytes: u64,
    pub cache_dir: String,
    pub cache_enabled: bool,
    pub library_download_count: u64,
    pub library_download_bytes: u64,
    pub library_download_dir: String,
    pub library_download_enabled: bool,
}

impl From<CacheStats> for FfiCacheStats {
    fn from(c: CacheStats) -> Self {
        Self {
            audio_count: c.audio_count as u64,
            audio_bytes: c.audio_bytes,
            lyric_count: c.lyric_count as u64,
            lyric_bytes: c.lyric_bytes,
            api_entry_count: c.api_entry_count as u64,
            total_bytes: c.total_bytes,
            max_bytes: c.max_bytes,
            cache_dir: c.cache_dir,
            cache_enabled: c.cache_enabled,
            library_download_count: c.library_download_count as u64,
            library_download_bytes: c.library_download_bytes,
            library_download_dir: c.library_download_dir,
            library_download_enabled: c.library_download_enabled,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiBackupScopeSelection {
    pub sources: bool,
    pub settings: bool,
    pub playlists: bool,
    pub quick_playlists: bool,
    pub favorites: bool,
}

impl From<FfiBackupScopeSelection> for BackupScopeSelection {
    fn from(s: FfiBackupScopeSelection) -> Self {
        Self {
            sources: s.sources,
            settings: s.settings,
            playlists: s.playlists,
            quick_playlists: s.quick_playlists,
            favorites: s.favorites,
        }
    }
}

#[derive(Debug, Clone, Copy, uniffi::Enum)]
pub enum FfiBackupImportMode {
    Merge,
    Replace,
}

impl From<FfiBackupImportMode> for BackupImportMode {
    fn from(m: FfiBackupImportMode) -> Self {
        match m {
            FfiBackupImportMode::Merge => Self::Merge,
            FfiBackupImportMode::Replace => Self::Replace,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiBackupInspectResult {
    pub format: String,
    pub version: u32,
    pub exported_at: u64,
    pub app_version: String,
    pub has_sources: bool,
    pub sources_count: u64,
    pub has_settings: bool,
    pub has_playlists: bool,
    pub playlists_count: u64,
    pub playlist_tracks_count: u64,
    pub has_quick_playlists: bool,
    pub quick_playlists_count: u64,
    pub has_favorites: bool,
    pub favorites_count: u64,
    pub has_webdav_credentials: bool,
}

impl From<BackupInspectResult> for FfiBackupInspectResult {
    fn from(r: BackupInspectResult) -> Self {
        Self {
            format: r.format,
            version: r.version,
            exported_at: r.exported_at,
            app_version: r.app_version,
            has_sources: r.has_sources,
            sources_count: r.sources_count as u64,
            has_settings: r.has_settings,
            has_playlists: r.has_playlists,
            playlists_count: r.playlists_count as u64,
            playlist_tracks_count: r.playlist_tracks_count as u64,
            has_quick_playlists: r.has_quick_playlists,
            quick_playlists_count: r.quick_playlists_count as u64,
            has_favorites: r.has_favorites,
            favorites_count: r.favorites_count as u64,
            has_webdav_credentials: r.has_webdav_credentials,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiBackupApplySummary {
    pub imported_sources: u64,
    pub total_sources: u64,
    pub applied_settings: bool,
    pub imported_playlists: u64,
    pub total_playlists: u64,
    pub imported_quick_playlists: u64,
    pub total_quick_playlists: u64,
    pub imported_favorites: u64,
    pub total_favorites: u64,
    pub library: FfiLibraryState,
    pub lx_sources: Vec<FfiLxSourceMeta>,
}

impl From<BackupApplySummary> for FfiBackupApplySummary {
    fn from(s: BackupApplySummary) -> Self {
        Self {
            imported_sources: s.imported_sources as u64,
            total_sources: s.total_sources as u64,
            applied_settings: s.applied_settings,
            imported_playlists: s.imported_playlists as u64,
            total_playlists: s.total_playlists as u64,
            imported_quick_playlists: s.imported_quick_playlists as u64,
            total_quick_playlists: s.total_quick_playlists as u64,
            imported_favorites: s.imported_favorites as u64,
            total_favorites: s.total_favorites as u64,
            library: s.library.into(),
            lx_sources: s.lx_sources.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiWebDavConfig {
    pub url: String,
    pub username: String,
    pub password: String,
    pub remote_path: String,
}

impl From<FfiWebDavConfig> for WebDavConfig {
    fn from(c: FfiWebDavConfig) -> Self {
        Self {
            url: c.url,
            username: c.username,
            password: c.password,
            remote_path: c.remote_path,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiWebDavTestResult {
    pub ok: bool,
    pub message: String,
    pub remote_exists: bool,
    pub remote_bytes: Option<u64>,
}

impl From<WebDavTestResult> for FfiWebDavTestResult {
    fn from(r: WebDavTestResult) -> Self {
        Self {
            ok: r.ok,
            message: r.message,
            remote_exists: r.remote_exists,
            remote_bytes: r.remote_bytes,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiWebDavUploadResult {
    pub synced_at: u64,
    pub bytes_uploaded: u64,
    pub inspect: FfiBackupInspectResult,
    pub settings: FfiAppSettings,
}

impl From<WebDavUploadResult> for FfiWebDavUploadResult {
    fn from(r: WebDavUploadResult) -> Self {
        Self {
            synced_at: r.synced_at,
            bytes_uploaded: r.bytes_uploaded as u64,
            inspect: r.inspect.into(),
            settings: r.settings.into(),
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiWebDavDownloadResult {
    pub synced_at: u64,
    pub summary: FfiBackupApplySummary,
}

impl From<WebDavDownloadResult> for FfiWebDavDownloadResult {
    fn from(r: WebDavDownloadResult) -> Self {
        Self {
            synced_at: r.synced_at,
            summary: r.summary.into(),
        }
    }
}

// MARK: - AriaCore UniFFI Object

#[derive(uniffi::Object)]
pub struct AriaCore {
    rt: tokio::runtime::Runtime,
    storage: Storage,
    cache: CacheManager,
    audio_proxy: AudioProxy,
    music_engine: MusicEngine,
    http_client: reqwest::Client,
}

impl AriaCore {
    fn sync_library_membership(&self) {
        let keys = self.storage.protected_library_track_keys();
        self.cache.set_protected_library_keys(keys.clone());
        self.cache.prune_library_downloads(&keys);
    }

    fn promote_all_library_tracks(&self) -> usize {
        let lib = self.storage.get_library();
        let mut tracks = lib.favorites;
        for pl in lib.playlists {
            tracks.extend(pl.tracks);
        }
        let adopted = self.cache.adopt_existing_library_files(&tracks);
        adopted + self.cache.promote_tracks_from_regular_cache(&tracks)
    }
}

#[uniffi::export]
impl AriaCore {
    #[uniffi::constructor]
    pub fn new(
        data_dir: String,
        cache_dir: String,
        download_dir: String,
    ) -> Result<Arc<Self>, AriaError> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(|e| err(format!("Tokio runtime error: {e}")))?;

        let data_path = PathBuf::from(&data_dir);
        let dl_path = if download_dir.trim().is_empty() {
            data_path.join("downloads")
        } else {
            PathBuf::from(&download_dir)
        };
        let storage = Storage::new_in_dirs(data_path.clone(), dl_path)?;

        let cache_base = if cache_dir.trim().is_empty() {
            data_path.join("cache")
        } else {
            PathBuf::from(&cache_dir)
        };
        let cache = CacheManager::new_with_dirs(&cache_base, &data_path.join("library_cache"))?;
        let keys = storage.protected_library_track_keys();
        cache.set_protected_library_keys(keys.clone());
        cache.prune_library_downloads(&keys);

        let audio_proxy = rt.block_on(AudioProxy::start())?;
        let music_engine = MusicEngine::new()?;
        let http_client = http_utils::build_direct_client(
            Duration::from_secs(5),
            Some(Duration::from_secs(20)),
        )?;

        Ok(Arc::new(Self {
            rt,
            storage,
            cache,
            audio_proxy,
            music_engine,
            http_client,
        }))
    }

    // ---- Music API ----

    pub fn music_search(
        &self,
        source: String,
        keyword: String,
        page: u32,
        limit: u32,
    ) -> Result<FfiSearchResult, AriaError> {
        let page = page.max(1);
        let limit = limit.clamp(1, 100);
        let cache_key = format!(
            "{}|{}|{}|{}",
            source.trim().to_ascii_lowercase(),
            keyword.trim().to_ascii_lowercase(),
            page,
            limit
        );
        if let Some(hit) = self.cache.get_cached_search(&cache_key) {
            return Ok(hit.into());
        }
        let res = self
            .rt
            .block_on(self.music_engine.search(&source, &keyword, page, limit))?;
        if !res.tracks.is_empty() {
            self.cache.put_cached_search(cache_key, res.clone());
        }
        Ok(res.into())
    }

    pub fn music_get_charts(&self, source: String) -> Result<Vec<FfiChartInfo>, AriaError> {
        let key = source.trim().to_ascii_lowercase();
        if let Some(hit) = self.cache.get_cached_charts(&key) {
            return Ok(hit.into_iter().map(Into::into).collect());
        }
        let res = self.rt.block_on(self.music_engine.get_charts(&source))?;
        if !res.is_empty() {
            self.cache.put_cached_charts(&key, res.clone());
        }
        Ok(res.into_iter().map(Into::into).collect())
    }

    pub fn music_get_chart_tracks(
        &self,
        source: String,
        chart_id: String,
        page: u32,
        limit: u32,
    ) -> Result<FfiSearchResult, AriaError> {
        let page = page.max(1);
        let limit = limit.clamp(1, 100);
        let key = format!(
            "{}|{}|{}|{}",
            source.trim().to_ascii_lowercase(),
            chart_id,
            page,
            limit
        );
        if let Some(hit) = self.cache.get_cached_chart_tracks(&key) {
            return Ok(hit.into());
        }
        let res = self.rt.block_on(
            self.music_engine
                .get_chart_tracks(&source, &chart_id, page, limit),
        )?;
        if !res.tracks.is_empty() {
            self.cache.put_cached_chart_tracks(key, res.clone());
        }
        Ok(res.into())
    }

    pub fn music_get_hot_playlists(
        &self,
        source: String,
        page: u32,
        limit: u32,
    ) -> Result<Vec<FfiPlaylistSummary>, AriaError> {
        let page = page.max(1);
        let limit = limit.clamp(1, 60);
        let key = format!("{}|{}|{}", source.trim().to_ascii_lowercase(), page, limit);
        if let Some(hit) = self.cache.get_cached_hot_playlists(&key) {
            return Ok(hit.into_iter().map(Into::into).collect());
        }
        let res = self
            .rt
            .block_on(self.music_engine.get_hot_playlists(&source, page, limit))?;
        if !res.is_empty() {
            self.cache.put_cached_hot_playlists(key, res.clone());
        }
        Ok(res.into_iter().map(Into::into).collect())
    }

    pub fn music_get_playlist_tracks(
        &self,
        source: String,
        playlist_id: String,
    ) -> Result<FfiPlaylistDetail, AriaError> {
        let key = format!("{}|{}", source.trim().to_ascii_lowercase(), playlist_id);
        if let Some(hit) = self.cache.get_cached_playlist_tracks(&key) {
            return Ok(hit.into());
        }
        let res = self
            .rt
            .block_on(self.music_engine.get_playlist_tracks(&source, &playlist_id))?;
        if !res.tracks.is_empty() {
            self.cache.put_cached_playlist_tracks(key, res.clone());
        }
        Ok(res.into())
    }

    pub fn music_find_fallback_candidates(
        &self,
        track: FfiTrack,
    ) -> Result<Vec<FfiTrack>, AriaError> {
        let core_track: Track = track.into();
        let list = self
            .rt
            .block_on(self.music_engine.find_fallback_candidates(&core_track));
        Ok(list.into_iter().map(Into::into).collect())
    }

    pub fn music_get_url(
        &self,
        track: FfiTrack,
        quality: Option<String>,
        skip_cache: bool,
    ) -> Result<FfiStreamInfo, AriaError> {
        let _rt_guard = self.rt.enter();
        let core_track: Track = track.into();
        let settings = self.storage.get_settings();
        let q = quality.unwrap_or_else(|| settings.quality.clone());

        self.cache
            .set_protected_track(Some(make_track_key(&core_track)));

        if !skip_cache {
            if settings.library_download_cache_enabled {
                if let Some((path, entry)) = self.cache.lookup_library_audio(&core_track) {
                    let local_path = path.to_string_lossy().to_string();
                    let proxy_url = self
                        .rt
                        .block_on(self.audio_proxy.register(local_path.clone(), HashMap::new()));
                    return Ok(FfiStreamInfo {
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
            if let Some((path, entry)) = self.cache.lookup_audio(&core_track, &q) {
                let local_path = path.to_string_lossy().to_string();
                let proxy_url = self
                    .rt
                    .block_on(self.audio_proxy.register(local_path.clone(), HashMap::new()));
                return Ok(FfiStreamInfo {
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

        let info = self
            .rt
            .block_on(self.music_engine.get_url(&core_track, &q, &self.audio_proxy))?;

        if settings.library_download_cache_enabled && self.cache.is_library_track(&core_track) {
            self.cache.schedule_library_audio_cache(
                core_track,
                q,
                info.quality.clone(),
                info.source.clone(),
                info.url.clone(),
                info.headers.clone(),
            );
        } else if settings.cache_enabled {
            self.cache.schedule_audio_cache(
                core_track,
                q,
                info.quality.clone(),
                info.source.clone(),
                info.url.clone(),
                info.headers.clone(),
                settings.cache_max_mb,
            );
        }

        Ok(info.into())
    }

    pub fn music_get_lyric(&self, track: FfiTrack) -> Result<FfiLyricData, AriaError> {
        let core_track: Track = track.into();
        if let Some(cached) = self.cache.lookup_lyric(&core_track) {
            return Ok(cached.into());
        }
        let lyric = self.rt.block_on(self.music_engine.get_lyric(&core_track))?;
        let settings = self.storage.get_settings();
        if settings.cache_enabled && !lyric.lyric.trim().is_empty() {
            let _ = self.cache.save_lyric(&core_track, &lyric);
        }
        Ok(lyric.into())
    }

    // ---- Proxy & Probe ----

    pub fn audio_proxy_register(
        &self,
        url: String,
        headers: Option<HashMap<String, String>>,
        track: Option<FfiTrack>,
        quality: Option<String>,
        actual_source: Option<String>,
    ) -> Result<String, AriaError> {
        let _rt_guard = self.rt.enter();
        let hdrs = headers.unwrap_or_default();
        let proxy_url = self
            .rt
            .block_on(self.audio_proxy.register(url.clone(), hdrs.clone()));
        if let Some(ft) = track {
            let t: Track = ft.into();
            let settings = self.storage.get_settings();
            self.cache.set_protected_track(Some(make_track_key(&t)));
            let q = quality.unwrap_or_else(|| settings.quality.clone());
            let src = actual_source.unwrap_or_else(|| t.source.clone());
            if settings.library_download_cache_enabled && self.cache.is_library_track(&t) {
                self.cache
                    .schedule_library_audio_cache(t, q.clone(), q, src, url, hdrs);
            } else if settings.cache_enabled {
                self.cache.schedule_audio_cache(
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

    pub fn audio_probe_url(
        &self,
        url: String,
        headers: Option<HashMap<String, String>>,
    ) -> FfiAudioProbeResult {
        self.rt
            .block_on(http_utils::probe_audio_stream(
                &self.http_client,
                &url,
                headers.as_ref(),
            ))
            .into()
    }

    pub fn http_proxy_request(
        &self,
        req: FfiProxyHttpRequest,
    ) -> Result<FfiProxyHttpResponse, AriaError> {
        let core_req = ProxyHttpRequest {
            url: req.url,
            method: req.method,
            headers: req.headers,
            body: req.body,
            timeout_ms: req.timeout_ms,
        };
        let resp = self
            .rt
            .block_on(http_utils::execute_http_proxy(&self.http_client, core_req))?;
        Ok(resp.into())
    }

    // ---- LX Sources ----

    pub fn lx_sources_list(&self) -> Vec<FfiLxSourceMeta> {
        self.storage
            .list_lx_sources()
            .into_iter()
            .map(Into::into)
            .collect()
    }

    pub fn lx_source_import_text(
        &self,
        script_text: String,
        origin_url: Option<String>,
    ) -> Result<FfiLxSourceMeta, AriaError> {
        Ok(self
            .storage
            .import_lx_source(&script_text, origin_url)?
            .into())
    }

    pub fn lx_source_import_url(&self, url: String) -> Result<FfiLxSourceMeta, AriaError> {
        let script_text = self.rt.block_on(http_utils::fetch_text_resilient(
            &self.http_client,
            &url,
            Duration::from_secs(20),
        ))
        .map_err(|e| err(format!("Failed to fetch LX script URL: {e}")))?;
        Ok(self
            .storage
            .import_lx_source(&script_text, Some(url))?
            .into())
    }

    pub fn lx_source_remove(&self, id: String) -> Result<bool, AriaError> {
        Ok(self.storage.remove_lx_source(&id)?)
    }

    pub fn lx_sources_set_active_list(&self, ids: Vec<String>) -> Result<Vec<String>, AriaError> {
        Ok(self.storage.set_active_lx_sources(ids)?)
    }

    pub fn lx_sources_reorder(
        &self,
        ordered_ids: Vec<String>,
    ) -> Result<Vec<FfiLxSourceMeta>, AriaError> {
        Ok(self
            .storage
            .reorder_lx_sources(ordered_ids)?
            .into_iter()
            .map(Into::into)
            .collect())
    }

    pub fn lx_source_set_primary(&self, id: String) -> Result<Vec<FfiLxSourceMeta>, AriaError> {
        Ok(self
            .storage
            .set_primary_lx_source(&id)?
            .into_iter()
            .map(Into::into)
            .collect())
    }

    pub fn lx_source_get_script(&self, id: String) -> Result<String, AriaError> {
        Ok(self.storage.get_lx_source_script(&id)?)
    }

    // ---- Library & Settings ----

    pub fn library_load(&self) -> FfiLibraryState {
        let lib = self.storage.get_library();
        let mut tracks = lib.favorites.clone();
        for pl in &lib.playlists {
            tracks.extend(pl.tracks.clone());
        }
        let _ = self.cache.adopt_existing_library_files(&tracks);
        self.sync_library_membership();
        lib.into()
    }

    pub fn library_toggle_favorite(&self, track: FfiTrack) -> Result<bool, AriaError> {
        let t: Track = track.into();
        let res = self.storage.toggle_favorite(t.clone())?;
        self.sync_library_membership();
        if res && self.storage.get_settings().library_download_cache_enabled {
            let _ = self.cache.promote_from_regular_cache(&t);
        }
        Ok(res)
    }

    pub fn library_create_playlist(
        &self,
        name: String,
        description: Option<String>,
        cover_url: Option<String>,
        pinned: bool,
        tracks: Vec<FfiTrack>,
    ) -> Result<FfiUserPlaylist, AriaError> {
        let core_tracks: Vec<Track> = tracks.into_iter().map(Into::into).collect();
        let res = self.storage.create_playlist_with_meta(
            name,
            description,
            cover_url,
            pinned,
            core_tracks,
        )?;
        self.sync_library_membership();
        if !res.tracks.is_empty() && self.storage.get_settings().library_download_cache_enabled {
            let _ = self.cache.promote_tracks_from_regular_cache(&res.tracks);
        }
        Ok(res.into())
    }

    pub fn library_update_playlist(
        &self,
        playlist_id: String,
        name: String,
        description: Option<String>,
        cover_url: Option<String>,
        pinned: Option<bool>,
    ) -> Result<FfiUserPlaylist, AriaError> {
        Ok(self
            .storage
            .update_playlist(&playlist_id, name, description, cover_url, pinned)?
            .into())
    }

    pub fn library_duplicate_playlist(
        &self,
        playlist_id: String,
        new_name: Option<String>,
    ) -> Result<FfiUserPlaylist, AriaError> {
        Ok(self
            .storage
            .duplicate_playlist(&playlist_id, new_name)?
            .into())
    }

    pub fn library_reorder_playlists(
        &self,
        ordered_ids: Vec<String>,
    ) -> Result<Vec<FfiUserPlaylist>, AriaError> {
        Ok(self
            .storage
            .reorder_playlists(ordered_ids)?
            .into_iter()
            .map(Into::into)
            .collect())
    }

    pub fn library_delete_playlist(&self, playlist_id: String) -> Result<bool, AriaError> {
        let res = self.storage.delete_playlist(&playlist_id)?;
        self.sync_library_membership();
        Ok(res)
    }

    pub fn library_add_tracks_to_playlist(
        &self,
        playlist_id: String,
        tracks: Vec<FfiTrack>,
    ) -> Result<FfiUserPlaylist, AriaError> {
        let core_tracks: Vec<Track> = tracks.into_iter().map(Into::into).collect();
        let added = core_tracks.clone();
        let (res, _, _) = self
            .storage
            .add_tracks_to_playlist(&playlist_id, core_tracks)?;
        self.sync_library_membership();
        if self.storage.get_settings().library_download_cache_enabled {
            let _ = self.cache.promote_tracks_from_regular_cache(&added);
        }
        Ok(res.into())
    }

    pub fn library_remove_tracks_from_playlist(
        &self,
        playlist_id: String,
        keys: Vec<String>,
    ) -> Result<FfiUserPlaylist, AriaError> {
        let (res, _) = self
            .storage
            .remove_tracks_from_playlist(&playlist_id, &keys)?;
        self.sync_library_membership();
        Ok(res.into())
    }

    pub fn library_clear_playlist(&self, playlist_id: String) -> Result<FfiUserPlaylist, AriaError> {
        let res = self.storage.clear_playlist(&playlist_id)?;
        self.sync_library_membership();
        Ok(res.into())
    }

    pub fn library_dedup_playlist(&self, playlist_id: String) -> Result<FfiUserPlaylist, AriaError> {
        let (res, _) = self.storage.dedup_playlist(&playlist_id)?;
        self.sync_library_membership();
        Ok(res.into())
    }

    pub fn library_sort_playlist(
        &self,
        playlist_id: String,
        sort_by: String,
        descending: bool,
    ) -> Result<FfiUserPlaylist, AriaError> {
        Ok(self
            .storage
            .sort_playlist(&playlist_id, &sort_by, descending)?
            .into())
    }

    pub fn library_replace_track(
        &self,
        old_id: String,
        old_source: String,
        new_track: FfiTrack,
    ) -> Result<FfiLibraryState, AriaError> {
        let t: Track = new_track.into();
        let res = self
            .storage
            .replace_library_track(&old_id, &old_source, t.clone())?;
        self.sync_library_membership();
        if self.storage.get_settings().library_download_cache_enabled {
            let _ = self.cache.promote_from_regular_cache(&t);
        }
        Ok(res.into())
    }

    pub fn library_record_history(&self, track: FfiTrack) -> Result<(), AriaError> {
        Ok(self.storage.record_history(track.into())?)
    }

    pub fn library_clear_history(&self) -> Result<(), AriaError> {
        Ok(self.storage.clear_history()?)
    }

    pub fn settings_save(&self, settings: FfiAppSettings) -> Result<FfiAppSettings, AriaError> {
        let saved = self.storage.save_settings(settings.into())?;
        if saved.library_download_cache_enabled {
            let _ = self.promote_all_library_tracks();
        }
        if saved.cache_max_mb > 0 {
            self.cache
                .evict_to_limit(saved.cache_max_mb.saturating_mul(1024 * 1024));
        }
        Ok(saved.into())
    }

    // ---- Stats & Downloads & Local ----

    pub fn stats_record_play(
        &self,
        track: FfiTrack,
        played_ms: u64,
    ) -> Result<FfiTrackPlayStat, AriaError> {
        Ok(self.storage.record_play(&track.into(), played_ms)?.into())
    }

    pub fn stats_list(&self) -> Vec<FfiTrackPlayStat> {
        self.storage
            .play_stats()
            .into_iter()
            .map(Into::into)
            .collect()
    }

    pub fn stats_clear(&self) -> Result<(), AriaError> {
        Ok(self.storage.clear_play_stats()?)
    }

    pub fn track_download(
        &self,
        track: FfiTrack,
        quality: Option<String>,
        stream_url: Option<String>,
        headers: Option<HashMap<String, String>>,
    ) -> Result<FfiDownloadRecord, AriaError> {
        let core_track: Track = track.into();
        let settings = self.storage.get_settings();
        let q = quality.unwrap_or_else(|| settings.quality.clone());

        if settings.library_download_cache_enabled {
            if let Some((cached_path, entry)) = self.cache.lookup_library_audio(&core_track) {
                return Ok(self
                    .rt
                    .block_on(local_music::copy_cached_to_download(
                        &self.storage,
                        &core_track,
                        &cached_path,
                        &entry.actual_quality,
                    ))?
                    .into());
            }
        }
        if let Some((cached_path, entry)) = self.cache.lookup_audio(&core_track, &q) {
            return Ok(self
                .rt
                .block_on(local_music::copy_cached_to_download(
                    &self.storage,
                    &core_track,
                    &cached_path,
                    &entry.actual_quality,
                ))?
                .into());
        }

        let (resolved_url, resolved_headers, resolved_quality) = match stream_url {
            Some(url) if !url.trim().is_empty() => (url, headers.unwrap_or_default(), q),
            _ => {
                let info = self.rt.block_on(self.music_engine.get_url(
                    &core_track,
                    &q,
                    &self.audio_proxy,
                ))?;
                (info.url, info.headers, info.quality)
            }
        };

        Ok(self
            .rt
            .block_on(local_music::download_track_to_disk(
                &self.storage,
                &core_track,
                &resolved_url,
                &resolved_headers,
                &resolved_quality,
            ))?
            .into())
    }

    pub fn downloads_list(&self) -> Vec<FfiDownloadRecord> {
        self.storage
            .list_downloads()
            .into_iter()
            .map(Into::into)
            .collect()
    }

    // ---- Cache ----

    pub fn cache_lookup_audio(
        &self,
        track: FfiTrack,
        quality: Option<String>,
    ) -> Option<FfiStreamInfo> {
        let core_track: Track = track.into();
        let settings = self.storage.get_settings();
        let q = quality.unwrap_or_else(|| settings.quality.clone());

        if settings.library_download_cache_enabled {
            if let Some((path, entry)) = self.cache.lookup_library_audio(&core_track) {
                self.cache
                    .set_protected_track(Some(make_track_key(&core_track)));
                let local_path = path.to_string_lossy().to_string();
                let proxy_url = self
                    .rt
                    .block_on(self.audio_proxy.register(local_path.clone(), HashMap::new()));
                return Some(FfiStreamInfo {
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
        if let Some((path, entry)) = self.cache.lookup_audio(&core_track, &q) {
            self.cache
                .set_protected_track(Some(make_track_key(&core_track)));
            let local_path = path.to_string_lossy().to_string();
            let proxy_url = self
                .rt
                .block_on(self.audio_proxy.register(local_path.clone(), HashMap::new()));
            return Some(FfiStreamInfo {
                url: local_path,
                proxy_url,
                quality: entry.actual_quality,
                source: entry.actual_source,
                headers: HashMap::new(),
                cached: true,
                cache_kind: Some("regular".to_string()),
            });
        }
        None
    }

    pub fn cache_lookup_lyric(&self, track: FfiTrack) -> Option<FfiLyricData> {
        self.cache.lookup_lyric(&track.into()).map(Into::into)
    }

    pub fn cache_save_lyric(&self, track: FfiTrack, lyric: FfiLyricData) -> Result<(), AriaError> {
        if self.storage.get_settings().cache_enabled {
            self.cache.save_lyric(&track.into(), &lyric.into())?;
        }
        Ok(())
    }

    pub fn cache_invalidate_track(&self, track: FfiTrack) {
        self.cache.invalidate_track_audio(&track.into());
    }

    pub fn cache_get_stats(&self) -> FfiCacheStats {
        let settings = self.storage.get_settings();
        self.cache
            .get_stats_full(
                settings.cache_enabled,
                settings.cache_max_mb,
                settings.library_download_cache_enabled,
            )
            .into()
    }

    pub fn cache_clear(
        &self,
        scope: String,
        preserve_library: Option<bool>,
    ) -> Result<FfiCacheStats, AriaError> {
        let settings = self.storage.get_settings();
        let keep = preserve_library.unwrap_or(settings.protect_favorite_cache);
        if scope.trim().eq_ignore_ascii_case("library_downloads") {
            self.cache.clear_library_downloads()?;
        } else if keep {
            let protected = self.storage.protected_library_track_keys();
            self.cache.clear_with_protected(&scope, Some(&protected))?;
        } else {
            self.cache.clear(&scope)?;
        }
        Ok(self
            .cache
            .get_stats_full(
                settings.cache_enabled,
                settings.cache_max_mb,
                settings.library_download_cache_enabled,
            )
            .into())
    }

    // ---- Backup & WebDAV ----

    pub fn backup_export_json(
        &self,
        scopes: FfiBackupScopeSelection,
        include_credentials: bool,
    ) -> Result<String, AriaError> {
        let bundle = backup::build_bundle(&self.storage, &scopes.into(), include_credentials)?;
        serde_json::to_string_pretty(&bundle).map_err(|e| err(e.to_string()))
    }

    pub fn backup_inspect_json(
        &self,
        json_text: String,
    ) -> Result<FfiBackupInspectResult, AriaError> {
        let bundle = backup::parse_bundle(&json_text)?;
        Ok(backup::inspect_bundle(&bundle).into())
    }

    pub fn backup_import_json(
        &self,
        json_text: String,
        scopes: FfiBackupScopeSelection,
        mode: FfiBackupImportMode,
        preserve_credentials: bool,
    ) -> Result<FfiBackupApplySummary, AriaError> {
        let bundle = backup::parse_bundle(&json_text)?;
        let summary = backup::apply_bundle(
            &self.storage,
            &bundle,
            &scopes.into(),
            mode.into(),
            preserve_credentials,
        )?;
        self.sync_library_membership();
        Ok(summary.into())
    }

    pub fn webdav_test(&self, config: FfiWebDavConfig) -> Result<FfiWebDavTestResult, AriaError> {
        Ok(self
            .rt
            .block_on(backup::webdav_test(&self.http_client, &config.into()))?
            .into())
    }

    pub fn webdav_upload(
        &self,
        config: FfiWebDavConfig,
        scopes: FfiBackupScopeSelection,
        include_credentials: bool,
    ) -> Result<FfiWebDavUploadResult, AriaError> {
        Ok(self
            .rt
            .block_on(backup::webdav_upload(
                &self.storage,
                &self.http_client,
                &config.into(),
                &scopes.into(),
                include_credentials,
            ))?
            .into())
    }

    pub fn webdav_inspect(
        &self,
        config: FfiWebDavConfig,
    ) -> Result<FfiBackupInspectResult, AriaError> {
        Ok(self
            .rt
            .block_on(backup::webdav_inspect(&self.http_client, &config.into()))?
            .into())
    }

    pub fn webdav_download(
        &self,
        config: FfiWebDavConfig,
        scopes: FfiBackupScopeSelection,
        mode: FfiBackupImportMode,
        preserve_credentials: bool,
    ) -> Result<FfiWebDavDownloadResult, AriaError> {
        let res = self.rt.block_on(backup::webdav_download(
            &self.storage,
            &self.http_client,
            &config.into(),
            &scopes.into(),
            mode.into(),
            preserve_credentials,
        ))?;
        self.sync_library_membership();
        Ok(res.into())
    }
}
