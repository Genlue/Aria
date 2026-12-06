use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub id: String,
    pub source: String,
    pub name: String,
    pub artist: String,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub cover_url: Option<String>,
    #[serde(default)]
    pub qualities: Vec<String>,
    #[serde(default)]
    pub extra: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    pub tracks: Vec<Track>,
    pub total: u32,
    pub page: u32,
    pub limit: u32,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChartInfo {
    pub id: String,
    pub source: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub cover_url: Option<String>,
    #[serde(default)]
    pub update_freq: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistSummary {
    pub id: String,
    pub source: String,
    pub name: String,
    #[serde(default)]
    pub creator: String,
    #[serde(default)]
    pub cover_url: Option<String>,
    #[serde(default)]
    pub play_count: u64,
    #[serde(default)]
    pub track_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistDetail {
    pub summary: PlaylistSummary,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StreamInfo {
    pub url: String,
    pub proxy_url: String,
    pub quality: String,
    pub source: String,
    #[serde(default)]
    pub headers: HashMap<String, String>,
    #[serde(default)]
    pub cached: bool,
    #[serde(default)]
    pub cache_kind: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LyricData {
    #[serde(default)]
    pub lyric: String,
    #[serde(default)]
    pub tlyric: Option<String>,
    #[serde(default)]
    pub rlyric: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UserPlaylist {
    pub id: String,
    pub name: String,
    pub created_at: u64,
    #[serde(default)]
    pub updated_at: u64,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub cover_url: Option<String>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    #[serde(default = "default_source")]
    pub default_source: String,
    #[serde(default = "default_quality")]
    pub quality: String,
    #[serde(default = "default_theme_mode")]
    pub theme_mode: String,
    #[serde(default = "default_accent_color")]
    pub accent_color: String,
    #[serde(default = "default_true")]
    pub show_translation: bool,
    #[serde(default)]
    pub download_dir: String,
    /// Custom cache root (hosts `cache/` and `library_cache/`). Empty = default app data dir.
    #[serde(default)]
    pub cache_dir: String,
    #[serde(default)]
    pub local_folders: Vec<String>,
    #[serde(default)]
    pub active_lx_source_id: Option<String>,
    #[serde(default)]
    pub active_lx_source_ids: Option<Vec<String>>,
    #[serde(default = "default_true")]
    pub protect_favorite_cache: bool,
    #[serde(default)]
    pub library_download_cache_enabled: bool,
    #[serde(default = "default_favorites_sort")]
    pub favorites_sort: String,
    #[serde(default = "default_page_size")]
    pub page_size: u32,
    #[serde(default = "default_true")]
    pub cache_enabled: bool,
    #[serde(default = "default_cache_max_mb")]
    pub cache_max_mb: u64,
    #[serde(default = "default_true")]
    pub prefetch_next: bool,
    #[serde(default = "default_volume")]
    pub volume: f64,
    #[serde(default = "default_play_mode")]
    pub play_mode: String,
    #[serde(default = "default_eq_preset")]
    pub eq_preset: String,
    #[serde(default = "default_eq_bands")]
    pub eq_bands: Vec<f64>,
    #[serde(default = "default_lyric_font_size")]
    pub lyric_font_size: f64,
    #[serde(default = "default_lyric_line_gap")]
    pub lyric_line_gap: f64,
    #[serde(default = "default_lyric_blur_strength")]
    pub lyric_blur_strength: f64,
    #[serde(default = "default_lyric_align")]
    pub lyric_align: String,
    #[serde(default)]
    pub lyric_anchor_offset: f64,
    #[serde(default = "default_lyric_active_scale")]
    pub lyric_active_scale: f64,
    #[serde(default = "default_lyric_dim_strength")]
    pub lyric_dim_strength: f64,
    #[serde(default = "default_nav_bg_style")]
    pub nav_bg_style: String,
    #[serde(default = "default_window_controls_style")]
    pub window_controls_style: String,
    #[serde(default = "default_true")]
    pub np_bg_flow: bool,
    #[serde(default = "default_np_bg_effect")]
    pub np_bg_effect: String,
    #[serde(default = "default_np_bg_intensity")]
    pub np_bg_intensity: f64,
    #[serde(default = "default_np_bg_speed")]
    pub np_bg_speed: f64,
    /// 沉浸播放页封面形态：`square`（正方形封面）或 `vinyl`（黑胶唱片）
    #[serde(default = "default_np_cover_mode")]
    pub np_cover_mode: String,
    #[serde(default = "default_webdav_url")]
    pub webdav_url: String,
    #[serde(default)]
    pub webdav_username: String,
    #[serde(default)]
    pub webdav_password: String,
    #[serde(default = "default_webdav_remote_path")]
    pub webdav_remote_path: String,
    #[serde(default)]
    pub webdav_last_sync_at: Option<u64>,
}

fn default_source() -> String {
    "all".to_string()
}

fn default_quality() -> String {
    "320k".to_string()
}

fn default_theme_mode() -> String {
    "dark".to_string()
}

fn default_accent_color() -> String {
    "indigo".to_string()
}

fn default_true() -> bool {
    true
}

fn default_favorites_sort() -> String {
    "added_desc".to_string()
}

fn default_page_size() -> u32 {
    50
}

fn default_cache_max_mb() -> u64 {
    1024
}

fn default_volume() -> f64 {
    0.8
}

fn default_play_mode() -> String {
    "loop_list".to_string()
}

fn default_eq_preset() -> String {
    "flat".to_string()
}

fn default_eq_bands() -> Vec<f64> {
    vec![0.0; 10]
}

fn default_lyric_font_size() -> f64 {
    26.0
}

fn default_lyric_line_gap() -> f64 {
    22.0
}

fn default_lyric_blur_strength() -> f64 {
    0.85
}

fn default_lyric_align() -> String {
    "left".to_string()
}

fn default_lyric_active_scale() -> f64 {
    1.08
}

fn default_lyric_dim_strength() -> f64 {
    1.0
}

fn default_nav_bg_style() -> String {
    "accent".to_string()
}

fn default_window_controls_style() -> String {
    "traffic_lights".to_string()
}

fn default_np_bg_effect() -> String {
    "fluid".to_string()
}

fn default_np_bg_intensity() -> f64 {
    1.0
}

fn default_np_bg_speed() -> f64 {
    1.0
}

fn default_np_cover_mode() -> String {
    "square".to_string()
}

fn default_webdav_url() -> String {
    "https://dav.jianguoyun.com/dav/".to_string()
}

fn default_webdav_remote_path() -> String {
    "Aria/aria-backup.json".to_string()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            default_source: default_source(),
            quality: default_quality(),
            theme_mode: default_theme_mode(),
            accent_color: default_accent_color(),
            show_translation: true,
            download_dir: String::new(),
            cache_dir: String::new(),
            local_folders: Vec::new(),
            active_lx_source_id: None,
            active_lx_source_ids: None,
            protect_favorite_cache: true,
            library_download_cache_enabled: false,
            favorites_sort: default_favorites_sort(),
            page_size: default_page_size(),
            cache_enabled: true,
            cache_max_mb: default_cache_max_mb(),
            prefetch_next: true,
            volume: default_volume(),
            play_mode: default_play_mode(),
            eq_preset: default_eq_preset(),
            eq_bands: default_eq_bands(),
            lyric_font_size: default_lyric_font_size(),
            lyric_line_gap: default_lyric_line_gap(),
            lyric_blur_strength: default_lyric_blur_strength(),
            lyric_align: default_lyric_align(),
            lyric_anchor_offset: 0.0,
            lyric_active_scale: default_lyric_active_scale(),
            lyric_dim_strength: default_lyric_dim_strength(),
            nav_bg_style: default_nav_bg_style(),
            window_controls_style: default_window_controls_style(),
            np_bg_flow: true,
            np_bg_effect: default_np_bg_effect(),
            np_bg_intensity: default_np_bg_intensity(),
            np_bg_speed: default_np_bg_speed(),
            np_cover_mode: default_np_cover_mode(),
            webdav_url: default_webdav_url(),
            webdav_username: String::new(),
            webdav_password: String::new(),
            webdav_remote_path: default_webdav_remote_path(),
            webdav_last_sync_at: None,
        }
    }
}

impl AppSettings {
    /// Returns the effective ordered list of active LX custom source IDs,
    /// preserving backwards compatibility with legacy `active_lx_source_id`.
    pub fn effective_lx_source_ids(&self) -> Vec<String> {
        if let Some(ref ids) = self.active_lx_source_ids {
            ids.clone()
        } else {
            self.active_lx_source_id.iter().cloned().collect()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct LibraryState {
    #[serde(default)]
    pub favorites: Vec<Track>,
    #[serde(default)]
    pub playlists: Vec<UserPlaylist>,
    #[serde(default)]
    pub history: Vec<Track>,
    #[serde(default)]
    pub settings: AppSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LxSourceMeta {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub homepage: String,
    #[serde(default)]
    pub origin_url: Option<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub created_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProxyHttpRequest {
    pub url: String,
    #[serde(default)]
    pub method: Option<String>,
    #[serde(default)]
    pub headers: Option<HashMap<String, String>>,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub timeout_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProxyHttpResponse {
    pub status_code: u16,
    pub headers: HashMap<String, String>,
    #[serde(default)]
    pub set_cookies: Vec<String>,
    pub body: String,
    pub is_base64: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AudioProbeResult {
    pub ok: bool,
    pub status_code: u16,
    #[serde(default)]
    pub content_type: String,
    #[serde(default)]
    pub total_bytes: u64,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DownloadRecord {
    pub id: String,
    pub track: Track,
    pub file_path: String,
    pub size_bytes: u64,
    pub quality: String,
    pub downloaded_at: u64,
}

/// 单曲播放统计：用于统计每首歌的有效播放次数与累计收听时长。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TrackPlayStat {
    pub track: Track,
    #[serde(default)]
    pub play_count: u64,
    #[serde(default)]
    pub last_played_at: u64,
    #[serde(default)]
    pub total_played_ms: u64,
}

impl TrackPlayStat {
    pub fn key(&self) -> String {
        format!("{}:{}", self.track.source, self.track.id)
    }
}

/// 播放统计持久化文件（`stats.json`）的根结构。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct PlayStats {
    #[serde(default)]
    pub tracks: Vec<TrackPlayStat>,
    #[serde(default)]
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CachedAudioEntry {
    pub cache_key: String,
    pub track_key: String,
    pub track: Track,
    pub requested_quality: String,
    pub actual_quality: String,
    pub actual_source: String,
    pub file_name: String,
    pub size_bytes: u64,
    pub created_at: u64,
    pub last_accessed_at: u64,
    pub play_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct CacheStats {
    pub audio_count: usize,
    pub audio_bytes: u64,
    pub lyric_count: usize,
    pub lyric_bytes: u64,
    pub api_entry_count: usize,
    pub total_bytes: u64,
    pub max_bytes: u64,
    pub cache_dir: String,
    pub cache_enabled: bool,
    #[serde(default)]
    pub library_download_count: usize,
    #[serde(default)]
    pub library_download_bytes: u64,
    #[serde(default)]
    pub library_download_dir: String,
    #[serde(default)]
    pub library_download_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    #[serde(default)]
    pub release_name: String,
    #[serde(default)]
    pub release_notes: String,
    #[serde(default)]
    pub published_at: String,
    #[serde(default)]
    pub html_url: String,
    #[serde(default)]
    pub asset_name: Option<String>,
    #[serde(default)]
    pub download_url: Option<String>,
    #[serde(default)]
    pub asset_size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BackupScopeSelection {
    #[serde(default = "default_true")]
    pub sources: bool,
    #[serde(default = "default_true")]
    pub settings: bool,
    #[serde(default = "default_true")]
    pub playlists: bool,
    #[serde(default = "default_true")]
    pub quick_playlists: bool,
    #[serde(default = "default_true")]
    pub favorites: bool,
}

impl Default for BackupScopeSelection {
    fn default() -> Self {
        Self {
            sources: true,
            settings: true,
            playlists: true,
            quick_playlists: true,
            favorites: true,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum BackupImportMode {
    #[default]
    Merge,
    Replace,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BackupLxSourceItem {
    pub meta: LxSourceMeta,
    pub script: String,
    #[serde(default)]
    pub is_primary: bool,
    #[serde(default)]
    pub active_order: Option<usize>,
}

fn default_backup_format() -> String {
    "aria-backup".to_string()
}

fn default_backup_version() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct BackupBundle {
    #[serde(default = "default_backup_format")]
    pub format: String,
    #[serde(default = "default_backup_version")]
    pub version: u32,
    #[serde(default)]
    pub exported_at: u64,
    #[serde(default)]
    pub app_version: String,
    #[serde(default)]
    pub scopes: Vec<String>,
    #[serde(default)]
    pub lx_sources: Option<Vec<BackupLxSourceItem>>,
    #[serde(default)]
    pub active_lx_source_ids: Option<Vec<String>>,
    #[serde(default)]
    pub settings: Option<AppSettings>,
    #[serde(default)]
    pub playlists: Option<Vec<UserPlaylist>>,
    #[serde(default)]
    pub quick_playlists: Option<Vec<UserPlaylist>>,
    #[serde(default)]
    pub favorites: Option<Vec<Track>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct BackupInspectResult {
    pub format: String,
    pub version: u32,
    pub exported_at: u64,
    pub app_version: String,
    pub has_sources: bool,
    pub sources_count: usize,
    pub has_settings: bool,
    pub has_playlists: bool,
    pub playlists_count: usize,
    pub playlist_tracks_count: usize,
    #[serde(default)]
    pub has_quick_playlists: bool,
    #[serde(default)]
    pub quick_playlists_count: usize,
    pub has_favorites: bool,
    pub favorites_count: usize,
    pub has_webdav_credentials: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct BackupApplySummary {
    pub imported_sources: usize,
    pub total_sources: usize,
    pub applied_settings: bool,
    pub imported_playlists: usize,
    pub total_playlists: usize,
    #[serde(default)]
    pub imported_quick_playlists: usize,
    #[serde(default)]
    pub total_quick_playlists: usize,
    pub imported_favorites: usize,
    pub total_favorites: usize,
    pub library: LibraryState,
    pub lx_sources: Vec<LxSourceMeta>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct WebDavConfig {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub remote_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct WebDavTestResult {
    pub ok: bool,
    pub message: String,
    pub remote_exists: bool,
    #[serde(default)]
    pub remote_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct WebDavUploadResult {
    pub synced_at: u64,
    pub bytes_uploaded: usize,
    pub inspect: BackupInspectResult,
    pub settings: AppSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct WebDavDownloadResult {
    pub synced_at: u64,
    pub summary: BackupApplySummary,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistOverview {
    pub id: String,
    pub name: String,
    pub created_at: u64,
    pub track_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct LibrarySummary {
    pub favorites_count: usize,
    pub playlists: Vec<PlaylistOverview>,
    pub history_count: usize,
    pub local_folders: Vec<String>,
    pub active_lx_source_ids: Vec<String>,
    pub lx_sources_count: usize,
    pub data_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct CopyMoveResult {
    pub from: String,
    pub to: String,
    pub moved: bool,
    pub copied: usize,
    pub skipped: usize,
    pub removed_from_source: usize,
    pub to_total: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LibraryTrackMatch {
    pub location: String,
    #[serde(default)]
    pub playlist_id: Option<String>,
    #[serde(default)]
    pub playlist_name: Option<String>,
    pub track: Track,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct PlayerRuntimeStatus {
    #[serde(default)]
    pub playing: bool,
    #[serde(default)]
    pub current_track: Option<Track>,
    #[serde(default)]
    pub position_ms: u64,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub queue_length: usize,
    #[serde(default)]
    pub queue_index: Option<usize>,
    #[serde(default)]
    pub play_mode: String,
    #[serde(default)]
    pub updated_at: u64,
}
