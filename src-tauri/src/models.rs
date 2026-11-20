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
    #[serde(default)]
    pub local_folders: Vec<String>,
    #[serde(default)]
    pub active_lx_source_id: Option<String>,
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

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            default_source: default_source(),
            quality: default_quality(),
            theme_mode: default_theme_mode(),
            accent_color: default_accent_color(),
            show_translation: true,
            download_dir: String::new(),
            local_folders: Vec::new(),
            active_lx_source_id: None,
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
