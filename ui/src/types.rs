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

impl Track {
    pub fn key(&self) -> String {
        format!("{}:{}", self.source, self.id)
    }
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

impl UserPlaylist {
    pub fn custom_cover(&self) -> Option<String> {
        self.cover_url
            .as_ref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }

    pub fn effective_cover_url(&self) -> Option<String> {
        if let Some(custom) = self.custom_cover() {
            return Some(custom);
        }
        self.tracks.iter().find_map(|t| {
            t.cover_url
                .as_ref()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        })
    }

    pub fn distinct_track_covers(&self, max: usize) -> Vec<String> {
        let mut out = Vec::new();
        for t in &self.tracks {
            if let Some(url) = t
                .cover_url
                .as_ref()
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
            {
                if !out.iter().any(|existing: &String| existing == url) {
                    out.push(url.to_string());
                    if out.len() >= max {
                        break;
                    }
                }
            }
        }
        out
    }

    pub fn total_duration_ms(&self) -> u64 {
        self.tracks.iter().map(|t| t.duration_ms).sum()
    }

    pub fn duplicate_count(&self) -> usize {
        let mut seen = std::collections::HashSet::new();
        let mut dups = 0usize;
        for t in &self.tracks {
            if !seen.insert(t.key()) {
                dups += 1;
            }
        }
        dups
    }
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
    "#0a84ff".to_string()
}

fn default_true() -> bool {
    true
}

pub fn default_favorites_sort() -> String {
    "added_desc".to_string()
}

pub fn default_page_size() -> u32 {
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

pub fn default_lyric_font_size() -> f64 {
    26.0
}

pub fn default_lyric_line_gap() -> f64 {
    22.0
}

pub fn default_lyric_blur_strength() -> f64 {
    0.85
}

pub fn default_lyric_align() -> String {
    "left".to_string()
}

pub fn default_lyric_active_scale() -> f64 {
    1.08
}

pub fn default_lyric_dim_strength() -> f64 {
    1.0
}

pub fn default_nav_bg_style() -> String {
    "accent".to_string()
}

pub fn default_window_controls_style() -> String {
    "traffic_lights".to_string()
}

pub fn default_np_bg_effect() -> String {
    "fluid".to_string()
}

pub fn default_np_bg_intensity() -> f64 {
    1.0
}

pub fn default_np_bg_speed() -> f64 {
    1.0
}

pub fn default_np_cover_mode() -> String {
    "square".to_string()
}

pub fn default_webdav_url() -> String {
    "https://dav.jianguoyun.com/dav/".to_string()
}

pub fn default_webdav_remote_path() -> String {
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
    pub fn effective_lx_source_ids(&self) -> Vec<String> {
        if let Some(ref ids) = self.active_lx_source_ids {
            ids.clone()
        } else {
            self.active_lx_source_id.iter().cloned().collect()
        }
    }

    pub fn effective_page_size(&self) -> usize {
        if self.page_size == 0 {
            default_page_size() as usize
        } else {
            self.page_size.clamp(10, 500) as usize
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
pub struct DownloadRecord {
    pub id: String,
    pub track: Track,
    pub file_path: String,
    pub size_bytes: u64,
    pub quality: String,
    pub downloaded_at: u64,
}

/// 单曲播放统计：播放次数 / 最近播放时间 / 累计收听时长。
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
        self.track.key()
    }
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
pub struct CacheLocationResult {
    pub cache_dir: String,
    pub library_download_dir: String,
    pub custom_cache_dir: String,
    pub moved_files: usize,
    pub failed_files: usize,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedLyricLine {
    pub time_ms: u64,
    pub text: String,
    pub translation: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LxInitInfo {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub homepage: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LxUpdateAlert {
    #[serde(default)]
    pub log: String,
    #[serde(default)]
    pub update_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LxInitResult {
    pub id: String,
    #[serde(default)]
    pub info: LxInitInfo,
    #[serde(default)]
    pub sources: HashMap<String, serde_json::Value>,
    pub ok: bool,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub update_alert: Option<LxUpdateAlert>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LxResolvedUrl {
    pub url: String,
    #[serde(default)]
    pub quality: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppPage {
    Discover,
    Search,
    Favorites,
    Playlists,
    Local,
    Sources,
    Settings,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PlaylistModalRequest {
    Create,
    Edit(UserPlaylist),
    Delete(UserPlaylist),
    Clear(UserPlaylist),
    Export(UserPlaylist),
    Import,
}

/// Format milliseconds into `mm:ss`.
pub fn format_duration(ms: u64) -> String {
    let total_secs = ms / 1000;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    format!("{mins:02}:{secs:02}")
}

/// Format total playlist duration into human-friendly Chinese summary (`X 小时 Y 分` / `Y 分 Z 秒`).
pub fn format_total_duration_cn(ms: u64) -> String {
    let total_secs = ms / 1000;
    if total_secs == 0 {
        return "0 分钟".to_string();
    }
    let hours = total_secs / 3600;
    let mins = (total_secs % 3600) / 60;
    let secs = total_secs % 60;
    if hours > 0 {
        if mins > 0 {
            format!("{hours} 小时 {mins} 分")
        } else {
            format!("{hours} 小时")
        }
    } else if mins > 0 {
        if secs > 0 && mins < 10 {
            format!("{mins} 分 {secs} 秒")
        } else {
            format!("{mins} 分钟")
        }
    } else {
        format!("{secs} 秒")
    }
}

/// Format UNIX epoch seconds into `YYYY-MM-DD`.
pub fn format_epoch_date(epoch_secs: u64) -> String {
    if epoch_secs == 0 {
        return String::new();
    }
    let date = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64((epoch_secs as f64) * 1000.0));
    let y = date.get_full_year();
    let m = date.get_month() + 1;
    let d = date.get_date();
    if y < 1970 || y > 9999 {
        return String::new();
    }
    format!("{y:04}-{m:02}-{d:02}")
}

/// Format byte sizes into human-readable B / KB / MB / GB strings.
pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

/// Human-friendly source badge label.
pub fn source_label(source: &str) -> &'static str {
    match source {
        "wy" => "网易云",
        "kw" => "酷我",
        "kg" => "酷狗",
        "tx" => "QQ音乐",
        "mg" => "咪咕",
        "local" => "本地",
        "all" => "聚合",
        _ => "扩展源",
    }
}

/// Parse LRC lyric string and optional translated LRC (`tlyric`) into sorted `ParsedLyricLine`s.
/// Supports `[mm:ss.xx]`, `[mm:ss.xxx]`, `[mm:ss:xx]`, `[mm:ss]`, `[offset:+/-ms]`,
/// multi-timestamp lines, `//` placeholder filtering, closest-timestamp matching, and inline bilingual fallback.
pub fn parse_lrc(lrc: &str, tlyric: Option<&str>) -> Vec<ParsedLyricLine> {
    let mut main_lines = parse_lrc_raw(lrc);
    if main_lines.is_empty() {
        return main_lines;
    }

    let mut matched_any = false;
    if let Some(trans_raw) = tlyric {
        let trans_lines: Vec<ParsedLyricLine> = parse_lrc_raw(trans_raw)
            .into_iter()
            .filter(|t| !is_empty_or_placeholder(&t.text))
            .collect();
        if !trans_lines.is_empty() {
            let mut used = vec![false; trans_lines.len()];
            for line in &mut main_lines {
                if is_metadata_lyric_line(&line.text) {
                    continue;
                }
                let mut best: Option<(usize, u64)> = None;
                for (t_idx, t_line) in trans_lines.iter().enumerate() {
                    if used[t_idx] {
                        continue;
                    }
                    let diff = t_line.time_ms.abs_diff(line.time_ms);
                    if diff <= 650 && best.is_none_or(|(_, b_diff)| diff < b_diff) {
                        best = Some((t_idx, diff));
                    }
                }
                if let Some((t_idx, _)) = best {
                    used[t_idx] = true;
                    line.translation = Some(trans_lines[t_idx].text.clone());
                    matched_any = true;
                }
            }
        }
    }

    if !matched_any {
        main_lines = merge_inline_bilingual_lines(main_lines);
    }

    main_lines
}

fn is_empty_or_placeholder(text: &str) -> bool {
    let t = text.trim();
    t.is_empty() || t == "//" || t == "/"
}

fn is_metadata_lyric_line(text: &str) -> bool {
    let t = text.trim();
    t.starts_with("作词")
        || t.starts_with("作曲")
        || t.starts_with("编曲")
        || t.starts_with("制作人")
        || t.starts_with("词：")
        || t.starts_with("曲：")
        || t.starts_with("词:")
        || t.starts_with("曲:")
}

fn merge_inline_bilingual_lines(lines: Vec<ParsedLyricLine>) -> Vec<ParsedLyricLine> {
    let mut same_ts_pairs = 0usize;
    let mut i = 0;
    while i + 1 < lines.len() {
        if lines[i].time_ms.abs_diff(lines[i + 1].time_ms) <= 50
            && lines[i].text != lines[i + 1].text
            && !is_metadata_lyric_line(&lines[i].text)
        {
            same_ts_pairs += 1;
            i += 2;
        } else {
            i += 1;
        }
    }
    if same_ts_pairs < 3 {
        return lines;
    }

    let mut merged = Vec::with_capacity(lines.len());
    let mut idx = 0;
    while idx < lines.len() {
        if idx + 1 < lines.len()
            && lines[idx].time_ms.abs_diff(lines[idx + 1].time_ms) <= 50
            && lines[idx].text != lines[idx + 1].text
            && !is_metadata_lyric_line(&lines[idx].text)
        {
            let mut base = lines[idx].clone();
            let tr = lines[idx + 1].text.trim().to_string();
            if !is_empty_or_placeholder(&tr) {
                base.translation = Some(tr);
            }
            merged.push(base);
            idx += 2;
        } else {
            merged.push(lines[idx].clone());
            idx += 1;
        }
    }
    merged
}

fn decode_lrc_entities(raw: &str) -> String {
    if !raw.contains('&') {
        return raw.to_string();
    }
    raw.replace("&nbsp;", " ")
        .replace("&#160;", " ")
        .replace("&apos;", "'")
        .replace("&#039;", "'")
        .replace("&#39;", "'")
        .replace("&quot;", "\"")
        .replace("&#34;", "\"")
        .replace("&lt;", "<")
        .replace("&#60;", "<")
        .replace("&gt;", ">")
        .replace("&#62;", ">")
        .replace("&amp;", "&")
}

fn parse_lrc_raw(raw: &str) -> Vec<ParsedLyricLine> {
    let mut out = Vec::new();
    let mut offset_ms: i64 = 0;
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(inner) = trimmed.strip_prefix("[offset:").and_then(|s| s.strip_suffix(']')) {
            if let Ok(off) = inner.trim().parse::<i64>() {
                offset_ms = off;
            }
            continue;
        }
        let mut rest = trimmed;
        let mut timestamps = Vec::new();
        while rest.starts_with('[') {
            if let Some(end) = rest.find(']') {
                let tag = &rest[1..end];
                if let Some(ms) = parse_lrc_timestamp(tag) {
                    let shifted = (ms as i64 - offset_ms).max(0) as u64;
                    timestamps.push(shifted);
                    rest = rest[end + 1..].trim_start();
                    continue;
                }
            }
            break;
        }
        if timestamps.is_empty() {
            continue;
        }
        let text = decode_lrc_entities(rest.trim());
        let text = text.trim().to_string();
        if text.is_empty() {
            continue;
        }
        for time_ms in timestamps {
            out.push(ParsedLyricLine {
                time_ms,
                text: text.clone(),
                translation: None,
            });
        }
    }
    out.sort_by_key(|l| l.time_ms);
    out
}

fn parse_lrc_timestamp(tag: &str) -> Option<u64> {
    let mut parts = tag.splitn(2, ':');
    let min_str = parts.next()?.trim();
    let sec_str = parts.next()?.trim();
    let mins: u64 = min_str.parse().ok()?;
    let (sec_whole, ms) = if let Some((s, frac)) = sec_str.split_once('.').or_else(|| sec_str.split_once(':')) {
        let s_val: u64 = s.parse().ok()?;
        let frac_trimmed = &frac[..frac.len().min(3)];
        let ms_val: u64 = match frac_trimmed.len() {
            0 => 0,
            1 => frac_trimmed.parse::<u64>().ok()? * 100,
            2 => frac_trimmed.parse::<u64>().ok()? * 10,
            _ => frac_trimmed.parse::<u64>().ok()?,
        };
        (s_val, ms_val)
    } else {
        (sec_str.parse().ok()?, 0)
    };
    Some(mins * 60_000 + sec_whole * 1_000 + ms)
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

/// Find the active lyric line index for `current_ms`.
#[allow(dead_code)]
pub fn active_lyric_index(lines: &[ParsedLyricLine], current_ms: u64) -> Option<usize> {
    if lines.is_empty() {
        return None;
    }
    let idx = lines.partition_point(|l| l.time_ms <= current_ms);
    if idx == 0 {
        None
    } else {
        Some(idx - 1)
    }
}

#[cfg(test)]
mod tests {
    use super::parse_lrc;

    #[test]
    fn parse_lrc_matches_translations_and_filters_placeholders() {
        let lrc = "[00:00.00]Lemon - 米津玄師\n[00:00.53]词：米津玄師\n[00:01.54]夢ならば\n[00:02.88]どれほどよかったでしょう\n";
        let tlyric = "[00:00.00]//\n[00:00.53]//\n[00:01.80]如果只是一场梦\n[00:02.95]那该有多好\n";
        let lines = parse_lrc(lrc, Some(tlyric));
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[0].translation, None);
        assert_eq!(lines[1].translation, None);
        assert_eq!(lines[2].translation.as_deref(), Some("如果只是一场梦"));
        assert_eq!(lines[3].translation.as_deref(), Some("那该有多好"));
    }

    #[test]
    fn parse_lrc_merges_inline_bilingual_lines_when_tlyric_missing() {
        let lrc = "[00:01.54]Line 1\n[00:01.54]第一行\n[00:05.00]Line 2\n[00:05.00]第二行\n[00:09.00]Line 3\n[00:09.00]第三行\n";
        let lines = parse_lrc(lrc, None);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].text, "Line 1");
        assert_eq!(lines[0].translation.as_deref(), Some("第一行"));
        assert_eq!(lines[2].translation.as_deref(), Some("第三行"));
    }
}
