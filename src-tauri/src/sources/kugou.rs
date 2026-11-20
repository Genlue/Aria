use std::collections::HashMap;
use std::time::Duration;

use base64::Engine as _;
use serde_json::Value;

use crate::models::{
    ChartInfo, LyricData, PlaylistDetail, PlaylistSummary, SearchResult, Track,
};
use crate::sources::{BoxFuture, MusicProvider, ResolvedUrl};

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
                            let name = item.get("rankname")?.as_str()?.to_string();
                            let description = item
                                .get("intro")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string();
                            let cover_url = item
                                .get("imgurl")
                                .and_then(|v| v.as_str())
                                .map(|s| s.replace("{size}", "400"));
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
            let url = format!(
                "http://m.kugou.com/plist/index?json=true&page={}",
                page
            );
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
                            let name = item.get("specialname")?.as_str()?.to_string();
                            let creator = item
                                .get("username")
                                .and_then(|v| v.as_str())
                                .unwrap_or("Kugou")
                                .to_string();
                            let cover_url = item
                                .get("imgurl")
                                .and_then(|v| v.as_str())
                                .map(|s| s.replace("{size}", "400"));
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
                    .unwrap_or("Kugou Playlist")
                    .to_string(),
                creator: info
                    .get("nickname")
                    .or_else(|| info.get("username"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("Kugou")
                    .to_string(),
                cover_url: info
                    .get("imgurl")
                    .and_then(|v| v.as_str())
                    .map(|s| s.replace("{size}", "400")),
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
            let hash = track
                .extra
                .get("hash")
                .and_then(|v| v.as_str())
                .unwrap_or(&track.id);
            let url = format!(
                "https://m.kugou.com/app/i/getSongInfo.php?cmd=playInfo&hash={}",
                urlencoding::encode(hash)
            );
            let data: Value = self
                .client
                .get(&url)
                .header("User-Agent", "Mozilla/5.0")
                .timeout(Duration::from_secs(6))
                .send()
                .await
                .map_err(|e| format!("Kugou playInfo failed: {e}"))?
                .json()
                .await
                .map_err(|e| format!("Kugou playInfo JSON failed: {e}"))?;

            let play_url = data
                .get("url")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    let err = data
                        .get("error")
                        .and_then(|v| v.as_str())
                        .unwrap_or("no playable url");
                    format!("Kugou unavailable: {err}")
                })?;

            Ok(ResolvedUrl {
                url: play_url.to_string(),
                quality: if quality.is_empty() {
                    "128k".to_string()
                } else {
                    quality.to_string()
                },
                headers: HashMap::new(),
            })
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
            let lyric = String::from_utf8_lossy(&decoded_bytes).to_string();

            Ok(LyricData {
                lyric,
                tlyric: None,
                rlyric: None,
            })
        })
    }
}

fn parse_kugou_track(item: &Value) -> Option<Track> {
    let hash = item.get("hash")?.as_str()?.trim().to_string();
    if hash.is_empty() {
        return None;
    }

    let raw_filename = item
        .get("filename")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let (parsed_artist, parsed_name) = if let Some((a, n)) = raw_filename.split_once(" - ") {
        (a.trim().to_string(), n.trim().to_string())
    } else {
        (String::new(), raw_filename.trim().to_string())
    };

    let name = item
        .get("songname")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or(parsed_name);

    let artist = item
        .get("singername")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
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
        .unwrap_or("")
        .to_string();

    let duration_secs = item
        .get("duration")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);

    let mut qualities = vec!["128k".to_string()];
    if item
        .get("320hash")
        .and_then(|v| v.as_str())
        .map(|s| !s.is_empty())
        .unwrap_or(false)
    {
        qualities.push("320k".to_string());
    }
    if item
        .get("sqhash")
        .and_then(|v| v.as_str())
        .map(|s| !s.is_empty())
        .unwrap_or(false)
    {
        qualities.push("flac".to_string());
    }

    let album_id = item
        .get("album_id")
        .and_then(|v| v.as_str().map(str::to_string).or_else(|| v.as_u64().map(|n| n.to_string())))
        .unwrap_or_default();

    Some(Track {
        id: hash.clone(),
        source: "kg".to_string(),
        name,
        artist,
        album,
        duration_ms: duration_secs.saturating_mul(1000),
        cover_url: None,
        qualities,
        extra: serde_json::json!({
            "hash": hash,
            "albumId": album_id,
        }),
    })
}
