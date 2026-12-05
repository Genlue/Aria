use std::collections::HashMap;
use std::time::Duration;

use serde_json::Value;

use crate::http_utils::{fallback_fresh_http1_client, fallback_system_proxy_client};
use crate::models::{
    ChartInfo, LyricData, PlaylistDetail, PlaylistSummary, SearchResult, Track,
};
use crate::sources::{clean_music_text, BoxFuture, MusicProvider, ResolvedUrl};

const MIN_FULL_SONG_BYTES: u64 = 650_000;

#[derive(Clone)]
pub struct NeteaseProvider {
    client: reqwest::Client,
}

impl NeteaseProvider {
    pub fn new(client: reqwest::Client) -> Self {
        Self { client }
    }

    fn default_headers() -> [(&'static str, &'static str); 3] {
        [
            ("Referer", "https://music.163.com/"),
            ("X-Real-IP", "118.88.88.88"),
            (
                "User-Agent",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36",
            ),
        ]
    }

    async fn request_json_resilient(
        &self,
        method: reqwest::Method,
        url: &str,
    ) -> Result<Value, String> {
        let clients = [
            &self.client,
            fallback_fresh_http1_client(),
            fallback_system_proxy_client(),
        ];
        let mut last_err = String::new();
        for c in clients {
            let mut req = c
                .request(method.clone(), url)
                .timeout(Duration::from_secs(8));
            for (k, v) in Self::default_headers() {
                req = req.header(k, v);
            }
            match req.send().await {
                Ok(resp) => {
                    let status = resp.status();
                    if !status.is_success() {
                        last_err = format!("HTTP {status}");
                        continue;
                    }
                    match resp.json::<Value>().await {
                        Ok(data) => {
                            if let Some(code) = data.get("code").and_then(|v| v.as_i64()) {
                                if code != 200 {
                                    let msg = data
                                        .get("message")
                                        .or_else(|| data.get("msg"))
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("API error");
                                    last_err = format!("NetEase code {code}: {msg}");
                                    continue;
                                }
                            }
                            return Ok(data);
                        }
                        Err(e) => {
                            last_err = format!("JSON error: {e}");
                        }
                    }
                }
                Err(e) => {
                    last_err = e.to_string();
                }
            }
        }
        Err(last_err)
    }

    async fn fetch_songs_by_ids(&self, ids: &[u64]) -> Result<Vec<Track>, String> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let c_param: Vec<Value> = ids
            .iter()
            .map(|id| serde_json::json!({ "id": id }))
            .collect();
        let c_json = serde_json::to_string(&c_param).map_err(|e| e.to_string())?;
        let url = format!(
            "https://music.163.com/api/v3/song/detail?c={}",
            urlencoding::encode(&c_json)
        );
        let data = self
            .request_json_resilient(reqwest::Method::GET, &url)
            .await
            .map_err(|e| format!("NetEase song/detail error: {e}"))?;

        let songs = data
            .get("songs")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();

        Ok(songs.iter().filter_map(parse_netease_track).collect())
    }
}

impl MusicProvider for NeteaseProvider {
    fn id(&self) -> &'static str {
        "wy"
    }

    fn search<'a>(
        &'a self,
        keyword: &'a str,
        page: u32,
        limit: u32,
    ) -> BoxFuture<'a, Result<SearchResult, String>> {
        Box::pin(async move {
            let offset = page.saturating_sub(1).saturating_mul(limit);
            let url = format!(
                "https://music.163.com/api/cloudsearch/pc?s={}&type=1&offset={}&limit={}",
                urlencoding::encode(keyword),
                offset,
                limit
            );
            let data = self
                .request_json_resilient(reqwest::Method::POST, &url)
                .await
                .map_err(|e| format!("NetEase search failed: {e}"))?;

            let result = data.get("result").unwrap_or(&Value::Null);
            let total = result
                .get("songCount")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32;
            let tracks = result
                .get("songs")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(parse_netease_track).collect())
                .unwrap_or_default();

            Ok(SearchResult {
                tracks,
                total,
                page,
                limit,
                source: "wy".to_string(),
            })
        })
    }

    fn get_charts<'a>(&'a self) -> BoxFuture<'a, Result<Vec<ChartInfo>, String>> {
        Box::pin(async move {
            let endpoints = [
                "https://music.163.com/api/toplist",
                "https://interface.music.163.com/api/toplist",
                "http://music.163.com/api/toplist",
            ];
            let mut last_err = String::new();
            for url in endpoints {
                match self.request_json_resilient(reqwest::Method::GET, url).await {
                    Ok(data) => {
                        let charts: Vec<ChartInfo> = data
                            .get("list")
                            .and_then(|v| v.as_array())
                            .map(|arr| arr.iter().take(24).filter_map(parse_netease_chart).collect())
                            .unwrap_or_default();
                        if !charts.is_empty() {
                            return Ok(charts);
                        }
                        last_err = "NetEase toplist returned empty list".to_string();
                    }
                    Err(e) => {
                        last_err = e;
                    }
                }
            }
            Err(format!("NetEase toplist failed: {last_err}"))
        })
    }

    fn get_chart_tracks<'a>(
        &'a self,
        chart_id: &'a str,
        page: u32,
        limit: u32,
    ) -> BoxFuture<'a, Result<SearchResult, String>> {
        Box::pin(async move {
            let detail = self.get_playlist_tracks(chart_id).await?;
            let total = detail.tracks.len() as u32;
            let offset = page.saturating_sub(1).saturating_mul(limit) as usize;
            let end = (offset + limit as usize).min(detail.tracks.len());
            let sliced = if offset < detail.tracks.len() {
                detail.tracks[offset..end].to_vec()
            } else {
                Vec::new()
            };
            Ok(SearchResult {
                tracks: sliced,
                total,
                page,
                limit,
                source: "wy".to_string(),
            })
        })
    }

    fn get_hot_playlists<'a>(
        &'a self,
        page: u32,
        limit: u32,
    ) -> BoxFuture<'a, Result<Vec<PlaylistSummary>, String>> {
        Box::pin(async move {
            let offset = page.saturating_sub(1).saturating_mul(limit);
            let cat = urlencoding::encode("全部");
            let endpoints = [
                format!(
                    "https://music.163.com/api/playlist/list?cat={cat}&order=hot&offset={offset}&limit={limit}"
                ),
                format!(
                    "https://interface.music.163.com/api/playlist/list?cat={cat}&order=hot&offset={offset}&limit={limit}"
                ),
                format!(
                    "https://music.163.com/api/playlist/highquality/list?cat={cat}&limit={limit}"
                ),
                format!(
                    "http://music.163.com/api/playlist/list?cat={cat}&order=hot&offset={offset}&limit={limit}"
                ),
            ];
            let mut last_err = String::new();
            for url in endpoints {
                match self
                    .request_json_resilient(reqwest::Method::GET, &url)
                    .await
                {
                    Ok(data) => {
                        let playlists: Vec<PlaylistSummary> = data
                            .get("playlists")
                            .and_then(|v| v.as_array())
                            .map(|arr| {
                                arr.iter()
                                    .take(limit as usize)
                                    .filter_map(parse_netease_playlist_summary)
                                    .collect()
                            })
                            .unwrap_or_default();
                        if !playlists.is_empty() {
                            return Ok(playlists);
                        }
                        last_err = "NetEase hot playlists returned empty list".to_string();
                    }
                    Err(e) => {
                        last_err = e;
                    }
                }
            }
            Err(format!("NetEase hot playlists failed: {last_err}"))
        })
    }

    fn get_playlist_tracks<'a>(
        &'a self,
        playlist_id: &'a str,
    ) -> BoxFuture<'a, Result<PlaylistDetail, String>> {
        Box::pin(async move {
            let pid = urlencoding::encode(playlist_id);
            let endpoints = [
                format!("https://music.163.com/api/v6/playlist/detail?id={pid}&n=100&s=0"),
                format!("https://interface.music.163.com/api/v6/playlist/detail?id={pid}&n=100&s=0"),
                format!("https://music.163.com/api/v3/playlist/detail?id={pid}&n=100&s=0"),
            ];
            let mut data = Value::Null;
            let mut last_err = String::new();
            for url in endpoints {
                match self
                    .request_json_resilient(reqwest::Method::GET, &url)
                    .await
                {
                    Ok(v) if v.get("playlist").is_some() => {
                        data = v;
                        break;
                    }
                    Ok(_) => {
                        last_err = "NetEase playlist missing 'playlist' field".to_string();
                    }
                    Err(e) => {
                        last_err = e;
                    }
                }
            }
            let pl = data
                .get("playlist")
                .ok_or_else(|| format!("NetEase playlist detail failed: {last_err}"))?;

            let summary = PlaylistSummary {
                id: pl
                    .get("id")
                    .and_then(|v| v.as_u64())
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| playlist_id.to_string()),
                source: "wy".to_string(),
                name: pl
                    .get("name")
                    .and_then(|v| v.as_str())
                    .map(clean_music_text)
                    .unwrap_or_else(|| "Playlist".to_string()),
                creator: pl
                    .get("creator")
                    .and_then(|c| c.get("nickname"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("NetEase")
                    .to_string(),
                cover_url: pl
                    .get("coverImgUrl")
                    .and_then(|v| v.as_str())
                    .map(to_https),
                play_count: pl.get("playCount").and_then(|v| v.as_u64()).unwrap_or(0),
                track_count: pl
                    .get("trackCount")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0) as u32,
            };

            let track_ids: Vec<u64> = pl
                .get("trackIds")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .take(50)
                        .filter_map(|item| item.get("id").and_then(|v| v.as_u64()))
                        .collect()
                })
                .unwrap_or_default();

            let mut tracks = pl
                .get("tracks")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(parse_netease_track).collect())
                .unwrap_or_else(Vec::new);

            if track_ids.len() > tracks.len() {
                if let Ok(full_tracks) = self.fetch_songs_by_ids(&track_ids).await {
                    if !full_tracks.is_empty() {
                        tracks = full_tracks;
                    }
                }
            }

            Ok(PlaylistDetail { summary, tracks })
        })
    }

    fn get_url<'a>(
        &'a self,
        track: &'a Track,
        quality: &'a str,
    ) -> BoxFuture<'a, Result<ResolvedUrl, String>> {
        Box::pin(async move {
            let (gd_br, wy_br, norm_quality) = map_netease_quality(quality);
            let is_long_track = track.duration_ms == 0 || track.duration_ms > 60_000;

            // 1. Try GDStudio public resolver first (handles VIP/restricted NetEase tracks reliably)
            let br_candidates: &[u32] = if gd_br == 999 {
                &[999, 320, 128]
            } else if gd_br == 320 {
                &[320, 128]
            } else {
                &[128]
            };
            for &br in br_candidates {
                let gd_url = format!(
                    "https://music-api.gdstudio.xyz/api.php?types=url&source=netease&id={}&br={}",
                    urlencoding::encode(&track.id),
                    br
                );
                if let Ok(resp) = self
                    .client
                    .get(&gd_url)
                    .header("User-Agent", "Mozilla/5.0")
                    .send()
                    .await
                {
                    if let Ok(data) = resp.json::<Value>().await {
                        let size = data.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
                        // Reject 30-second audition clips disguised as full songs
                        if is_long_track && size > 0 && size < MIN_FULL_SONG_BYTES {
                            continue;
                        }
                        if let Some(u) = data
                            .get("url")
                            .and_then(|v| v.as_str())
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                        {
                            let actual_br = data.get("br").and_then(|v| v.as_u64()).unwrap_or(br as u64);
                            let actual_q = if actual_br >= 900 || u.contains(".flac") {
                                "flac"
                            } else if actual_br <= 160 {
                                "128k"
                            } else {
                                "320k"
                            };
                            let mut headers = HashMap::new();
                            headers.insert(
                                "Referer".to_string(),
                                "https://music.163.com/".to_string(),
                            );
                            return Ok(ResolvedUrl {
                                url: u.to_string(),
                                quality: actual_q.to_string(),
                                headers,
                            });
                        }
                    }
                }
            }

            // 2. Fallback to NetEase direct player/url endpoint (strictly filtering out freeTrialInfo 30s clips)
            let api_url = format!(
                "https://music.163.com/api/song/enhance/player/url?ids=[{}]&br={}",
                urlencoding::encode(&track.id),
                wy_br
            );
            let mut req = self.client.get(&api_url);
            for (k, v) in Self::default_headers() {
                req = req.header(k, v);
            }
            if let Ok(resp) = req.send().await {
                if let Ok(data) = resp.json::<Value>().await {
                    if let Some(item) = data.get("data").and_then(|d| d.get(0)) {
                        let is_trial = item
                            .get("freeTrialInfo")
                            .map(|v| !v.is_null())
                            .unwrap_or(false);
                        let size = item.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
                        let too_small = is_long_track && size > 0 && size < MIN_FULL_SONG_BYTES;

                        if !is_trial && !too_small {
                            if let Some(u) = item
                                .get("url")
                                .and_then(|v| v.as_str())
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                            {
                                let mut headers = HashMap::new();
                                headers.insert(
                                    "Referer".to_string(),
                                    "https://music.163.com/".to_string(),
                                );
                                return Ok(ResolvedUrl {
                                    url: u.to_string(),
                                    quality: norm_quality.to_string(),
                                    headers,
                                });
                            }
                        }
                    }
                }
            }

            // 3. Fallback to NetEase outer URL ONLY for non-VIP tracks (fee != 1 and fee != 4)
            let fee = track
                .extra
                .get("fee")
                .and_then(|v| v.as_u64())
                .unwrap_or(0);
            if fee != 1 && fee != 4 {
                let outer = format!(
                    "https://music.163.com/song/media/outer/url?id={}.mp3",
                    track.id
                );
                if let Ok(head_resp) = self.client.head(&outer).send().await {
                    let final_url = head_resp.url().to_string();
                    let content_len = head_resp
                        .headers()
                        .get(reqwest::header::CONTENT_LENGTH)
                        .and_then(|v| v.to_str().ok())
                        .and_then(|s| s.parse::<u64>().ok())
                        .unwrap_or(0);
                    let size_ok = !is_long_track || content_len == 0 || content_len >= MIN_FULL_SONG_BYTES;
                    if head_resp.status().is_success() && !final_url.contains("404") && size_ok {
                        let mut headers = HashMap::new();
                        headers.insert("Referer".to_string(), "https://music.163.com/".to_string());
                        return Ok(ResolvedUrl {
                            url: final_url,
                            quality: "128k".to_string(),
                            headers,
                        });
                    }
                }
            }

            Err(format!(
                "NetEase returned no full playable audio URL for track {}",
                track.id
            ))
        })
    }

    fn get_lyric<'a>(&'a self, track: &'a Track) -> BoxFuture<'a, Result<LyricData, String>> {
        Box::pin(async move {
            let url = format!(
                "https://music.163.com/api/song/lyric?id={}&lv=1&kv=1&tv=-1&rv=1",
                urlencoding::encode(&track.id)
            );
            let data = self
                .request_json_resilient(reqwest::Method::GET, &url)
                .await
                .map_err(|e| format!("NetEase lyric failed: {e}"))?;

            let lyric = data
                .get("lrc")
                .and_then(|v| v.get("lyric"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();

            let tlyric = data
                .get("tlyric")
                .and_then(|v| v.get("lyric"))
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string());

            let rlyric = data
                .get("romalrc")
                .and_then(|v| v.get("lyric"))
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string());

            Ok(LyricData {
                lyric,
                tlyric,
                rlyric,
            })
        })
    }
}

fn json_id_string(val: &Value) -> Option<String> {
    val.as_u64()
        .map(|n| n.to_string())
        .or_else(|| val.as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string))
}

fn parse_netease_chart(item: &Value) -> Option<ChartInfo> {
    let id = json_id_string(item.get("id")?)?;
    let name = clean_music_text(item.get("name")?.as_str()?);
    let description = item
        .get("description")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let cover_url = item
        .get("coverImgUrl")
        .and_then(|v| v.as_str())
        .map(to_https);
    let update_freq = item
        .get("updateFrequency")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    Some(ChartInfo {
        id,
        source: "wy".to_string(),
        name,
        description,
        cover_url,
        update_freq,
    })
}

fn parse_netease_playlist_summary(item: &Value) -> Option<PlaylistSummary> {
    let id = json_id_string(item.get("id")?)?;
    let name = clean_music_text(item.get("name")?.as_str()?);
    let creator = item
        .get("creator")
        .and_then(|c| c.get("nickname"))
        .and_then(|v| v.as_str())
        .unwrap_or("NetEase")
        .to_string();
    let cover_url = item
        .get("coverImgUrl")
        .and_then(|v| v.as_str())
        .map(to_https);
    let play_count = item.get("playCount").and_then(|v| v.as_u64()).unwrap_or(0);
    let track_count = item
        .get("trackCount")
        .and_then(|v| v.as_u64())
        .unwrap_or(0) as u32;
    Some(PlaylistSummary {
        id,
        source: "wy".to_string(),
        name,
        creator,
        cover_url,
        play_count,
        track_count,
    })
}

fn parse_netease_track(song: &Value) -> Option<Track> {
    let id = song.get("id")?.as_u64()?.to_string();
    let name = clean_music_text(song.get("name")?.as_str()?);
    if name.is_empty() {
        return None;
    }

    let artists = song
        .get("ar")
        .or_else(|| song.get("artists"))
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|a| a.get("name").and_then(|n| n.as_str()))
                .map(clean_music_text)
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" / ")
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Unknown Artist".to_string());

    let al = song.get("al").or_else(|| song.get("album"));
    let album = al
        .and_then(|a| a.get("name"))
        .and_then(|v| v.as_str())
        .map(clean_music_text)
        .unwrap_or_default();
    let album_id = al
        .and_then(|a| a.get("id"))
        .and_then(|v| v.as_u64())
        .map(|n| n.to_string())
        .unwrap_or_default();
    let cover_url = al
        .and_then(|a| a.get("picUrl"))
        .and_then(|v| v.as_str())
        .map(to_https);

    let duration_ms = song
        .get("dt")
        .or_else(|| song.get("duration"))
        .and_then(|v| v.as_u64())
        .unwrap_or(0);

    let mut qualities = vec!["128k".to_string()];
    if song.get("h").map(|v| !v.is_null()).unwrap_or(false) {
        qualities.push("320k".to_string());
    }
    if song.get("sq").map(|v| !v.is_null()).unwrap_or(false) {
        qualities.push("flac".to_string());
    }
    if song.get("hr").map(|v| !v.is_null()).unwrap_or(false) {
        qualities.push("flac24bit".to_string());
    }

    let fee = song.get("fee").and_then(|v| v.as_u64()).unwrap_or(0);
    let mv = song.get("mv").and_then(|v| v.as_u64()).unwrap_or(0);
    let no_copyright = song
        .get("noCopyrightRcmd")
        .map(|v| !v.is_null())
        .unwrap_or(false);

    Some(Track {
        id: id.clone(),
        source: "wy".to_string(),
        name,
        artist: artists,
        album,
        duration_ms,
        cover_url,
        qualities,
        extra: serde_json::json!({
            "songId": id,
            "songmid": id,
            "albumId": album_id,
            "fee": fee,
            "mv": mv,
            "noCopyright": no_copyright,
        }),
    })
}

fn map_netease_quality(q: &str) -> (u32, u32, &'static str) {
    match q.trim().to_ascii_lowercase().as_str() {
        "128k" => (128, 128000, "128k"),
        "192k" => (192, 192000, "320k"),
        "flac" | "flac24bit" => (999, 999000, "flac"),
        _ => (320, 320000, "320k"),
    }
}

fn to_https(url: &str) -> String {
    let https = if let Some(rest) = url.strip_prefix("http://") {
        format!("https://{rest}")
    } else {
        url.to_string()
    };
    if https.contains("music.126.net") && !https.contains("param=") {
        if https.contains('?') {
            format!("{https}&param=500y500")
        } else {
            format!("{https}?param=500y500")
        }
    } else {
        https
    }
}
