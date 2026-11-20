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

/// Format milliseconds into `mm:ss`.
pub fn format_duration(ms: u64) -> String {
    let total_secs = ms / 1000;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    format!("{mins:02}:{secs:02}")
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
/// Supports `[mm:ss.xx]`, `[mm:ss.xxx]`, `[mm:ss]`, and multi-timestamp lines like `[00:12.34][01:20.00]Line`.
pub fn parse_lrc(lrc: &str, tlyric: Option<&str>) -> Vec<ParsedLyricLine> {
    let mut main_lines = parse_lrc_raw(lrc);
    if main_lines.is_empty() {
        return main_lines;
    }

    if let Some(trans_raw) = tlyric {
        let trans_lines = parse_lrc_raw(trans_raw);
        if !trans_lines.is_empty() {
            for line in &mut main_lines {
                if let Some(matched) = trans_lines
                    .iter()
                    .find(|t| t.time_ms.abs_diff(line.time_ms) <= 350 && !t.text.is_empty())
                {
                    line.translation = Some(matched.text.clone());
                }
            }
        }
    }

    main_lines
}

fn parse_lrc_raw(raw: &str) -> Vec<ParsedLyricLine> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut rest = trimmed;
        let mut timestamps = Vec::new();
        while rest.starts_with('[') {
            if let Some(end) = rest.find(']') {
                let tag = &rest[1..end];
                if let Some(ms) = parse_lrc_timestamp(tag) {
                    timestamps.push(ms);
                    rest = rest[end + 1..].trim_start();
                    continue;
                }
            }
            break;
        }
        if timestamps.is_empty() {
            continue;
        }
        let text = rest.trim().to_string();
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
    let (sec_whole, ms) = if let Some((s, frac)) = sec_str.split_once('.') {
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

/// Find the active lyric line index for `current_ms`.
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
