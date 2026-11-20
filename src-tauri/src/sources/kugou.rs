use std::collections::HashMap;
use std::io::Read;
use std::time::Duration;

use base64::Engine as _;
use flate2::read::ZlibDecoder;
use md5::{Digest, Md5};
use serde_json::Value;

use crate::models::{
    ChartInfo, LyricData, PlaylistDetail, PlaylistSummary, SearchResult, Track,
};
use crate::sources::{clean_music_text, BoxFuture, MusicProvider, ResolvedUrl};

#[derive(Clone)]
pub struct KugouProvider {
    client: reqwest::Client,
}

impl KugouProvider {
    pub fn new(client: reqwest::Client) -> Self {
        Self { client }
    }
}

impl MusicProvider for KugouProvider {
    fn id(&self) -> &'static str {
        "kg"
    }

    fn search<'a>(
        &'a self,
        keyword: &'a str,
        page: u32,
        limit: u32,
    ) -> BoxFuture<'a, Result<SearchResult, String>> {
        Box::pin(async move {
            let url = format!(
                "http://mobilecdn.kugou.com/api/v3/search/song?format=json&keyword={}&page={}&pagesize={}&showtype=1",
                urlencoding::encode(keyword),
                page,
                limit
            );
            let data: Value = self
                .client
                .get(&url)
                .header("User-Agent", "Mozilla/5.0")
                .timeout(Duration::from_secs(6))
                .send()
                .await
                .map_err(|e| format!("Kugou search failed: {e}"))?
                .json()
                .await
                .map_err(|e| format!("Kugou search JSON failed: {e}"))?;

            let info_obj = data.get("data").unwrap_or(&Value::Null);
            let total = info_obj
                .get("total")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32;
            let tracks = info_obj
                .get("info")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(parse_kugou_track).collect())
                .unwrap_or_default();

            Ok(SearchResult {
                tracks,
                total,
                page,
                limit,
                source: "kg".to_string(),
            })
        })
    }

    fn get_charts<'a>(&'a self) -> BoxFuture<'a, Result<Vec<ChartInfo>, String>> {
        Box::pin(async move {
            let url = "http://mobilecdnbj.kugou.com/api/v3/rank/list?version=9108&plat=0&showtype=2&parentid=0&apiver=6&area_code=1&withsong=1";
            let data: Value = self
                .client
                .get(url)
                .header("User-Agent", "Mozilla/5.0")
                .timeout(Duration::from_secs(6))
                .send()
                .await
                .map_err(|e| format!("Kugou charts failed: {e}"))?
                .json()
                .await
                .map_err(|e| format!("Kugou charts JSON failed: {e}"))?;

            let charts = data
                .get("data")
                .and_then(|d| d.get("info"))
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .take(24)
                        .filter_map(|item| {
                            let id = item.get("rankid")?.as_u64()?.to_string();
                            let name = clean_music_text(item.get("rankname")?.as_str()?);
                            let description = item
                                .get("intro")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string();
                            let cover_url = item
                                .get("imgurl")
                                .and_then(|v| v.as_str())
                                .map(normalize_kugou_img);
                            let update_freq = item
                                .get("update_frequency")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string();
                            Some(ChartInfo {
                                id,
                                source: "kg".to_string(),
                                name,
                                description,
                                cover_url,
                                update_freq,
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();

            Ok(charts)
        })
    }

    fn get_chart_tracks<'a>(
        &'a self,
        chart_id: &'a str,
        page: u32,
        limit: u32,
    ) -> BoxFuture<'a, Result<SearchResult, String>> {
        Box::pin(async move {
            let url = format!(
                "http://mobilecdnbj.kugou.com/api/v3/rank/song?version=9108&ranktype=1&rankid={}&page={}&pagesize={}",
                urlencoding::encode(chart_id),
                page,
                limit
            );
            let data: Value = self
                .client
                .get(&url)
                .header("User-Agent", "Mozilla/5.0")
                .timeout(Duration::from_secs(6))
                .send()
                .await
                .map_err(|e| format!("Kugou chart tracks failed: {e}"))?
                .json()
                .await
                .map_err(|e| format!("Kugou chart tracks JSON failed: {e}"))?;

            let d = data.get("data").unwrap_or(&Value::Null);
            let total = d.get("total").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let tracks = d
                .get("info")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(parse_kugou_track).collect())
                .unwrap_or_default();

            Ok(SearchResult {
                tracks,
                total,
                page,
                limit,
                source: "kg".to_string(),
            })
        })
    }

    fn get_hot_playlists<'a>(
        &'a self,
        page: u32,
        limit: u32,
    ) -> BoxFuture<'a, Result<Vec<PlaylistSummary>, String>> {
        Box::pin(async move {
            let url = format!("http://m.kugou.com/plist/index?json=true&page={}", page);
            let data: Value = self
                .client
                .get(&url)
                .header("User-Agent", "Mozilla/5.0")
                .timeout(Duration::from_secs(6))
                .send()
                .await
                .map_err(|e| format!("Kugou hot playlists failed: {e}"))?
                .json()
                .await
                .map_err(|e| format!("Kugou hot playlists JSON failed: {e}"))?;

            let playlists = data
                .get("plist")
                .and_then(|p| p.get("list"))
                .and_then(|l| l.get("info"))
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .take(limit as usize)
                        .filter_map(|item| {
                            let id = item
                                .get("specialid")
                                .and_then(|v| v.as_u64())
                                .map(|v| v.to_string())?;
                            let name = clean_music_text(item.get("specialname")?.as_str()?);
                            let creator = item
                                .get("username")
                                .and_then(|v| v.as_str())
                                .unwrap_or("Kugou")
                                .to_string();
                            let cover_url = item
                                .get("imgurl")
                                .and_then(|v| v.as_str())
                                .map(normalize_kugou_img);
                            let play_count = item
                                .get("playcount")
                                .and_then(|v| v.as_u64())
                                .unwrap_or(0);
                            let track_count = item
                                .get("songcount")
                                .and_then(|v| v.as_u64())
                                .unwrap_or(0) as u32;
                            Some(PlaylistSummary {
                                id,
                                source: "kg".to_string(),
                                name,
                                creator,
                                cover_url,
                                play_count,
                                track_count,
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();

            Ok(playlists)
        })
    }

    fn get_playlist_tracks<'a>(
        &'a self,
        playlist_id: &'a str,
    ) -> BoxFuture<'a, Result<PlaylistDetail, String>> {
        Box::pin(async move {
            let url = format!(
                "http://m.kugou.com/plist/list/{}?json=true",
                urlencoding::encode(playlist_id)
            );
            let data: Value = self
                .client
                .get(&url)
                .header("User-Agent", "Mozilla/5.0")
                .timeout(Duration::from_secs(6))
                .send()
                .await
                .map_err(|e| format!("Kugou playlist detail failed: {e}"))?
                .json()
                .await
                .map_err(|e| format!("Kugou playlist detail JSON failed: {e}"))?;

            let info = data
                .get("info")
                .and_then(|i| i.get("list"))
                .unwrap_or(&Value::Null);

            let tracks: Vec<Track> = data
                .get("list")
                .and_then(|l| l.get("list"))
                .and_then(|l| l.get("info"))
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(parse_kugou_track).collect())
                .unwrap_or_default();

            let summary = PlaylistSummary {
                id: playlist_id.to_string(),
                source: "kg".to_string(),
                name: info
                    .get("specialname")
                    .and_then(|v| v.as_str())
                    .map(clean_music_text)
                    .unwrap_or_else(|| "Kugou Playlist".to_string()),
                creator: info
                    .get("nickname")
                    .or_else(|| info.get("username"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("Kugou")
                    .to_string(),
                cover_url: info
                    .get("imgurl")
                    .and_then(|v| v.as_str())
                    .map(normalize_kugou_img),
                play_count: info.get("playcount").and_then(|v| v.as_u64()).unwrap_or(0),
                track_count: tracks.len() as u32,
            };

            Ok(PlaylistDetail { summary, tracks })
        })
    }

    fn get_url<'a>(
        &'a self,
        track: &'a Track,
        quality: &'a str,
    ) -> BoxFuture<'a, Result<ResolvedUrl, String>> {
        Box::pin(async move {
            let hash_128 = track
                .extra
                .get("hash")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(&track.id)
                .to_ascii_lowercase();
            let hash_320 = track
                .extra
                .get("320hash")
                .or_else(|| track.extra.get("hash320"))
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_ascii_lowercase())
                .unwrap_or_default();
            let hash_flac = track
                .extra
                .get("sqhash")
                .or_else(|| track.extra.get("hashFlac"))
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_ascii_lowercase())
                .unwrap_or_default();

            // Build ordered candidate (quality_label, hash) list from requested quality down to 128k
            let mut candidates: Vec<(&'static str, String)> = Vec::new();
            match quality.trim().to_ascii_lowercase().as_str() {
                "flac" | "flac24bit" => {
                    if !hash_flac.is_empty() {
                        candidates.push(("flac", hash_flac));
                    }
                    if !hash_320.is_empty() {
                        candidates.push(("320k", hash_320));
                    }
                    candidates.push(("128k", hash_128));
                }
                "320k" => {
                    if !hash_320.is_empty() {
                        candidates.push(("320k", hash_320));
                    }
                    candidates.push(("128k", hash_128));
                }
                _ => {
                    candidates.push(("128k", hash_128));
                }
            }

            let is_long_track = track.duration_ms == 0 || track.duration_ms > 60_000;
            let mut last_err = String::from("no playable url");

            for (q_label, h) in &candidates {
                // 1. Try Kugou trackercdn v2 (supports 128k / 320k / flac hashes directly)
                let key = md5_hex(&format!("{h}kgcloudv2"));
                let tracker_url = format!(
                    "http://trackercdn.kugou.com/i/v2/?cmd=25&hash={}&key={}&pid=1&behavior=play",
                    urlencoding::encode(h),
                    key
                );
                if let Ok(resp) = self
                    .client
                    .get(&tracker_url)
                    .header("User-Agent", "Mozilla/5.0")
                    .timeout(Duration::from_secs(5))
                    .send()
                    .await
                {
                    if let Ok(data) = resp.json::<Value>().await {
                        // Reject 60-second trial clips that carry trans_param.hash_offset
                        let has_trial_offset = data
                            .get("trans_param")
                            .and_then(|tp| tp.get("hash_offset"))
                            .map(|v| !v.is_null())
                            .unwrap_or(false);
                        let time_len = data.get("timeLength").and_then(|v| v.as_u64()).unwrap_or(0);
                        let is_truncated = is_long_track && time_len > 0 && time_len < 45;

                        if !has_trial_offset && !is_truncated {
                            let url_opt = data
                                .get("url")
                                .and_then(|v| {
                                    v.as_array()
                                        .and_then(|arr| arr.first())
                                        .and_then(|x| x.as_str())
                                        .or_else(|| v.as_str())
                                })
                                .map(str::trim)
                                .filter(|s| !s.is_empty());

                            if let Some(play_url) = url_opt {
                                return Ok(ResolvedUrl {
                                    url: play_url.to_string(),
                                    quality: (*q_label).to_string(),
                                    headers: HashMap::new(),
                                });
                            }
                        }
                    }
                }

                // 2. Fallback to m.kugou.com playInfo
                let mobile_url = format!(
                    "https://m.kugou.com/app/i/getSongInfo.php?cmd=playInfo&hash={}",
                    urlencoding::encode(h)
                );
                if let Ok(resp) = self
                    .client
                    .get(&mobile_url)
                    .header("User-Agent", "Mozilla/5.0")
                    .header("Referer", "https://m.kugou.com/")
                    .timeout(Duration::from_secs(5))
                    .send()
                    .await
                {
                    if let Ok(data) = resp.json::<Value>().await {
                        let time_len = data.get("timeLength").and_then(|v| v.as_u64()).unwrap_or(0);
                        let is_truncated = is_long_track && time_len > 0 && time_len < 45;
                        if !is_truncated {
                            if let Some(play_url) = data
                                .get("url")
                                .and_then(|v| v.as_str())
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                            {
                                return Ok(ResolvedUrl {
                                    url: play_url.to_string(),
                                    quality: (*q_label).to_string(),
                                    headers: HashMap::new(),
                                });
                            }
                        }
                        if let Some(err) = data.get("error").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                            last_err = err.to_string();
                        }
                    }
                }
            }

            Err(format!("Kugou unavailable: {last_err}"))
        })
    }

    fn get_lyric<'a>(&'a self, track: &'a Track) -> BoxFuture<'a, Result<LyricData, String>> {
        Box::pin(async move {
            let hash = track
                .extra
                .get("hash")
                .and_then(|v| v.as_str())
                .unwrap_or(&track.id);
            let duration = track.duration_ms.max(1000);
            let kw = format!("{} - {}", track.artist, track.name);
            let search_url = format!(
                "http://lyrics.kugou.com/search?ver=1&man=yes&client=pc&keyword={}&hash={}&timelength={}&lrctxt=1",
                urlencoding::encode(&kw),
                urlencoding::encode(hash),
                duration
            );
            let search_data: Value = self
                .client
                .get(&search_url)
                .header("KG-RC", "1")
                .header("KG-THash", "expand_search_manager.cpp:852736169:451")
                .header("User-Agent", "KuGou2012-9020-ExpandSearchManager")
                .timeout(Duration::from_secs(6))
                .send()
                .await
                .map_err(|e| format!("Kugou lyric search failed: {e}"))?
                .json()
                .await
                .map_err(|e| format!("Kugou lyric search JSON failed: {e}"))?;

            let candidate = search_data
                .get("candidates")
                .and_then(|v| v.as_array())
                .and_then(|arr| arr.first())
                .ok_or_else(|| "Kugou lyric not found".to_string())?;

            let cid = candidate
                .get("id")
                .and_then(|v| v.as_str().map(str::to_string).or_else(|| v.as_u64().map(|n| n.to_string())))
                .ok_or_else(|| "Missing lyric candidate id".to_string())?;
            let accesskey = candidate
                .get("accesskey")
                .and_then(|v| v.as_str())
                .ok_or_else(|| "Missing lyric accesskey".to_string())?;

            // 1. Prefer KRC format (contains synced translations + romanization in `[language:...]`)
            let krc_url = format!(
                "http://lyrics.kugou.com/download?ver=1&client=pc&id={}&accesskey={}&fmt=krc&charset=utf8",
                urlencoding::encode(&cid),
                urlencoding::encode(accesskey)
            );
            if let Ok(resp) = self
                .client
                .get(&krc_url)
                .header("User-Agent", "Mozilla/5.0")
                .timeout(Duration::from_secs(6))
                .send()
                .await
            {
                if let Ok(dl_data) = resp.json::<Value>().await {
                    if let Some(b64) = dl_data.get("content").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                        if let Ok(parsed) = decode_krc_to_lyric(b64) {
                            if !parsed.lyric.trim().is_empty() {
                                return Ok(parsed);
                            }
                        }
                    }
                }
            }

            // 2. Fallback to plain LRC
            let dl_url = format!(
                "http://lyrics.kugou.com/download?ver=1&client=pc&id={}&accesskey={}&fmt=lrc&charset=utf8",
                urlencoding::encode(&cid),
                urlencoding::encode(accesskey)
            );
            let dl_data: Value = self
                .client
                .get(&dl_url)
                .header("User-Agent", "Mozilla/5.0")
                .timeout(Duration::from_secs(6))
                .send()
                .await
                .map_err(|e| format!("Kugou lyric download failed: {e}"))?
                .json()
                .await
                .map_err(|e| format!("Kugou lyric download JSON failed: {e}"))?;

            let b64 = dl_data
                .get("content")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let decoded_bytes = base64::engine::general_purpose::STANDARD
                .decode(b64)
                .map_err(|e| format!("Kugou lyric base64 decode failed: {e}"))?;
            let lyric = clean_music_text(&String::from_utf8_lossy(&decoded_bytes));

            Ok(LyricData {
                lyric,
                tlyric: None,
                rlyric: None,
            })
        })
    }
}

const KRC_KEY: [u8; 16] = [
    0x40, 0x47, 0x61, 0x77, 0x5e, 0x32, 0x74, 0x47,
    0x51, 0x36, 0x31, 0x2d, 0xce, 0xd2, 0x6e, 0x69,
];

fn format_ms_tag(ms: u64) -> String {
    let total_cs = ms / 10;
    let mins = total_cs / 6000;
    let rem_cs = total_cs % 6000;
    let secs = rem_cs / 100;
    let cs = rem_cs % 100;
    format!("[{mins:02}:{secs:02}.{cs:02}]")
}

fn strip_krc_word_tags(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_tag = false;
    for ch in raw.chars() {
        if ch == '<' {
            in_tag = true;
        } else if ch == '>' {
            in_tag = false;
        } else if !in_tag {
            out.push(ch);
        }
    }
    clean_music_text(out.trim())
}

pub(crate) fn decode_krc_to_lyric(raw_b64: &str) -> Result<LyricData, String> {
    let encrypted = base64::engine::general_purpose::STANDARD
        .decode(raw_b64.trim())
        .map_err(|e| format!("KRC base64 decode failed: {e}"))?;
    if encrypted.len() <= 4 || &encrypted[..4] != b"krc1" {
        return Err("Invalid KRC magic header".to_string());
    }

    let xored: Vec<u8> = encrypted[4..]
        .iter()
        .enumerate()
        .map(|(i, b)| b ^ KRC_KEY[i % KRC_KEY.len()])
        .collect();

    let mut decoder = ZlibDecoder::new(xored.as_slice());
    let mut krc_text = String::new();
    decoder
        .read_to_string(&mut krc_text)
        .map_err(|e| format!("KRC zlib decompress failed: {e}"))?;

    parse_krc_text(&krc_text)
}

pub(crate) fn parse_krc_text(krc_text: &str) -> Result<LyricData, String> {
    let mut trans_lines: Vec<String> = Vec::new();
    let mut roma_lines: Vec<String> = Vec::new();
    let mut lyric_lines: Vec<(u64, String)> = Vec::new();

    for raw_line in krc_text.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("[language:") {
            if let Some(b64) = rest.strip_suffix(']') {
                if let Ok(lang_bytes) = base64::engine::general_purpose::STANDARD.decode(b64.trim()) {
                    if let Ok(lang_val) = serde_json::from_slice::<Value>(&lang_bytes) {
                        if let Some(arr) = lang_val.get("content").and_then(|v| v.as_array()) {
                            for item in arr {
                                let kind = item.get("type").and_then(|v| v.as_i64()).unwrap_or(-1);
                                let rows = item
                                    .get("lyricContent")
                                    .and_then(|v| v.as_array())
                                    .map(|entries| {
                                        entries
                                            .iter()
                                            .map(|row| {
                                                row.as_array()
                                                    .map(|parts| {
                                                        parts
                                                            .iter()
                                                            .filter_map(|p| p.as_str())
                                                            .collect::<Vec<_>>()
                                                            .join("")
                                                    })
                                                    .unwrap_or_default()
                                            })
                                            .collect::<Vec<_>>()
                                    })
                                    .unwrap_or_default();
                                if kind == 1 && trans_lines.is_empty() {
                                    trans_lines = rows;
                                } else if kind == 0 && roma_lines.is_empty() {
                                    roma_lines = rows;
                                }
                            }
                        }
                    }
                }
            }
            continue;
        }

        if let Some(inner) = line.strip_prefix('[') {
            if let Some((tag, content)) = inner.split_once(']') {
                if let Some((start_str, _dur_str)) = tag.split_once(',') {
                    if let Ok(start_ms) = start_str.trim().parse::<u64>() {
                        let text = strip_krc_word_tags(content);
                        lyric_lines.push((start_ms, text));
                    }
                }
            }
        }
    }

    let mut lrc = String::new();
    let mut tlrc = String::new();
    let mut rlrc = String::new();
    let mut has_trans = false;
    let mut has_roma = false;

    for (idx, (ms, text)) in lyric_lines.iter().enumerate() {
        let ts = format_ms_tag(*ms);
        if !text.trim().is_empty() {
            lrc.push_str(&format!("{ts}{}\n", text.trim()));
        }
        if let Some(t) = trans_lines.get(idx) {
            let cleaned = clean_music_text(t.trim());
            if !cleaned.is_empty() && cleaned != "//" {
                tlrc.push_str(&format!("{ts}{cleaned}\n"));
                has_trans = true;
            }
        }
        if let Some(r) = roma_lines.get(idx) {
            let cleaned = clean_music_text(r.trim());
            if !cleaned.is_empty() && cleaned != "//" {
                rlrc.push_str(&format!("{ts}{cleaned}\n"));
                has_roma = true;
            }
        }
    }

    Ok(LyricData {
        lyric: lrc,
        tlyric: if has_trans { Some(tlrc) } else { None },
        rlyric: if has_roma { Some(rlrc) } else { None },
    })
}

fn md5_hex(input: &str) -> String {
    let mut hasher = Md5::new();
    hasher.update(input.as_bytes());
    let digest = hasher.finalize();
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn normalize_kugou_img(raw: &str) -> String {
    raw.trim()
        .replace("{size}", "400")
        .replace("http://", "https://")
}

fn parse_kugou_track(item: &Value) -> Option<Track> {
    let hash = item
        .get("hash")
        .and_then(|v| v.as_str())?
        .trim()
        .to_ascii_lowercase();
    if hash.is_empty() {
        return None;
    }

    let raw_filename = item
        .get("filename")
        .and_then(|v| v.as_str())
        .map(clean_music_text)
        .unwrap_or_default();
    let (parsed_artist, parsed_name) = if let Some((a, n)) = raw_filename.split_once(" - ") {
        (a.trim().to_string(), n.trim().to_string())
    } else {
        (String::new(), raw_filename.trim().to_string())
    };

    let name = item
        .get("songname")
        .and_then(|v| v.as_str())
        .map(clean_music_text)
        .filter(|s| !s.is_empty())
        .unwrap_or(parsed_name);
    if name.is_empty() {
        return None;
    }

    let artist = item
        .get("singername")
        .and_then(|v| v.as_str())
        .map(clean_music_text)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            if parsed_artist.is_empty() {
                "Unknown Artist".to_string()
            } else {
                parsed_artist
            }
        });

    let album = item
        .get("album_name")
        .and_then(|v| v.as_str())
        .map(clean_music_text)
        .unwrap_or_default();

    let duration_secs = item
        .get("duration")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);

    let hash_320 = item
        .get("320hash")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default();
    let hash_flac = item
        .get("sqhash")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default();

    let size_128 = item.get("filesize").and_then(|v| v.as_u64()).unwrap_or(0);
    let size_320 = item.get("320filesize").and_then(|v| v.as_u64()).unwrap_or(0);
    let size_flac = item.get("sqfilesize").and_then(|v| v.as_u64()).unwrap_or(0);

    let mut qualities = vec!["128k".to_string()];
    if !hash_320.is_empty() {
        qualities.push("320k".to_string());
    }
    if !hash_flac.is_empty() {
        qualities.push("flac".to_string());
    }

    let album_id = item
        .get("album_id")
        .and_then(|v| {
            v.as_str()
                .map(str::to_string)
                .or_else(|| v.as_u64().map(|n| n.to_string()))
        })
        .unwrap_or_default();
    let audio_id = item
        .get("audio_id")
        .and_then(|v| {
            v.as_str()
                .map(str::to_string)
                .or_else(|| v.as_u64().map(|n| n.to_string()))
        })
        .unwrap_or_default();
    let album_audio_id = item
        .get("album_audio_id")
        .and_then(|v| {
            v.as_str()
                .map(str::to_string)
                .or_else(|| v.as_u64().map(|n| n.to_string()))
        })
        .unwrap_or_default();

    let cover_url = item
        .get("trans_param")
        .and_then(|tp| tp.get("union_cover"))
        .and_then(|v| v.as_str())
        .or_else(|| item.get("imgurl").and_then(|v| v.as_str()))
        .or_else(|| item.get("img").and_then(|v| v.as_str()))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(normalize_kugou_img);

    let privilege = item.get("privilege").and_then(|v| v.as_u64()).unwrap_or(0);

    Some(Track {
        id: hash.clone(),
        source: "kg".to_string(),
        name,
        artist,
        album,
        duration_ms: duration_secs.saturating_mul(1000),
        cover_url,
        qualities,
        extra: serde_json::json!({
            "hash": hash,
            "320hash": hash_320,
            "sqhash": hash_flac,
            "hash320": hash_320,
            "hashFlac": hash_flac,
            "size128": size_128,
            "size320": size_320,
            "sizeFlac": size_flac,
            "albumId": album_id,
            "audioId": audio_id,
            "albumAudioId": album_audio_id,
            "songmid": if album_audio_id.is_empty() { audio_id } else { album_audio_id },
            "privilege": privilege,
        }),
    })
}
