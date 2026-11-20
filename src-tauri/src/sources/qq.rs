use std::collections::HashMap;
use std::time::Duration;

use base64::Engine as _;
use serde_json::Value;

use crate::models::{
    ChartInfo, LyricData, PlaylistDetail, PlaylistSummary, SearchResult, Track,
};
use crate::sources::{clean_music_text, BoxFuture, MusicProvider, ResolvedUrl};

#[derive(Clone)]
pub struct QqProvider {
    client: reqwest::Client,
}

impl QqProvider {
    pub fn new(client: reqwest::Client) -> Self {
        Self { client }
    }

    async fn musicu(&self, payload: Value) -> Result<Value, String> {
        self.client
            .post("https://u.y.qq.com/cgi-bin/musicu.fcg")
            .header("Referer", "https://y.qq.com/")
            .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64)")
            .timeout(Duration::from_secs(6))
            .json(&payload)
            .send()
            .await
            .map_err(|e| format!("QQ musicu request failed: {e}"))?
            .json()
            .await
            .map_err(|e| format!("QQ musicu JSON failed: {e}"))
    }
}

impl MusicProvider for QqProvider {
    fn id(&self) -> &'static str {
        "tx"
    }

    fn search<'a>(
        &'a self,
        keyword: &'a str,
        page: u32,
        limit: u32,
    ) -> BoxFuture<'a, Result<SearchResult, String>> {
        Box::pin(async move {
            let url = format!(
                "https://c.y.qq.com/soso/fcgi-bin/client_search_cp?p={}&n={}&w={}&format=json&inCharset=utf8&outCharset=utf-8&t=0",
                page,
                limit,
                urlencoding::encode(keyword)
            );
            let data: Value = self
                .client
                .get(&url)
                .header("Referer", "https://y.qq.com/")
                .header("User-Agent", "Mozilla/5.0")
                .timeout(Duration::from_secs(6))
                .send()
                .await
                .map_err(|e| format!("QQ search failed: {e}"))?
                .json()
                .await
                .map_err(|e| format!("QQ search JSON failed: {e}"))?;

            let song_obj = data
                .get("data")
                .and_then(|d| d.get("song"))
                .unwrap_or(&Value::Null);
            let total = song_obj
                .get("totalnum")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32;

            let mut tracks = Vec::new();
            if let Some(arr) = song_obj.get("list").and_then(|v| v.as_array()) {
                for item in arr {
                    if let Some(t) = parse_qq_track(item) {
                        tracks.push(t);
                    }
                    if let Some(grp) = item.get("grp").and_then(|v| v.as_array()) {
                        for sub in grp {
                            if tracks.len() >= limit as usize {
                                break;
                            }
                            if let Some(st) = parse_qq_track(sub) {
                                if !tracks.iter().any(|x| x.id == st.id) {
                                    tracks.push(st);
                                }
                            }
                        }
                    }
                    if tracks.len() >= limit as usize {
                        break;
                    }
                }
            }

            Ok(SearchResult {
                tracks,
                total,
                page,
                limit,
                source: "tx".to_string(),
            })
        })
    }

    fn get_charts<'a>(&'a self) -> BoxFuture<'a, Result<Vec<ChartInfo>, String>> {
        Box::pin(async move {
            let url = "https://c.y.qq.com/v8/fcg-bin/fcg_myqq_toplist.fcg?g_tk=1928093487&inCharset=utf-8&outCharset=utf-8&notice=0&format=json&uin=0&needNewCode=1&platform=h5";
            let data: Value = self
                .client
                .get(url)
                .header("Referer", "https://y.qq.com/")
                .header("User-Agent", "Mozilla/5.0")
                .timeout(Duration::from_secs(6))
                .send()
                .await
                .map_err(|e| format!("QQ toplist failed: {e}"))?
                .json()
                .await
                .map_err(|e| format!("QQ toplist JSON failed: {e}"))?;

            let charts = data
                .get("data")
                .and_then(|d| d.get("topList"))
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .take(24)
                        .filter_map(|item| {
                            let id = item.get("id")?.as_u64()?.to_string();
                            let name = clean_music_text(item.get("topTitle")?.as_str()?);
                            let cover_url = item
                                .get("picUrl")
                                .and_then(|v| v.as_str())
                                .map(|s| s.replace("http://", "https://"));
                            Some(ChartInfo {
                                id,
                                source: "tx".to_string(),
                                name,
                                description: String::new(),
                                cover_url,
                                update_freq: String::new(),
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
            let (id_str, period) = chart_id.split_once(':').unwrap_or((chart_id, ""));
            let top_id: u64 = id_str
                .parse()
                .map_err(|_| format!("Invalid QQ chart id: {chart_id}"))?;
            let offset = page.saturating_sub(1).saturating_mul(limit);

            // Try classic v8 toplist endpoint first (works without needing period)
            let v8_url = format!(
                "https://c.y.qq.com/v8/fcg-bin/fcg_v8_toplist_cp.fcg?tpl=3&page=detail&topid={}&type=top&song_begin={}&song_num={}&g_tk=5381&loginUin=0&hostUin=0&format=json&inCharset=utf8&outCharset=utf-8&notice=0&platform=yqq&needNewCode=0",
                top_id, offset, limit
            );
            if let Ok(resp) = self
                .client
                .get(&v8_url)
                .header("Referer", "https://y.qq.com/")
                .header("User-Agent", "Mozilla/5.0")
                .timeout(Duration::from_secs(6))
                .send()
                .await
            {
                if let Ok(data) = resp.json::<Value>().await {
                    if let Some(songlist) = data.get("songlist").and_then(|v| v.as_array()) {
                        let tracks: Vec<Track> = songlist
                            .iter()
                            .filter_map(|item| item.get("data").and_then(parse_qq_track))
                            .collect();
                        if !tracks.is_empty() {
                            let total = data
                                .get("total_song_num")
                                .and_then(|v| v.as_u64())
                                .unwrap_or(tracks.len() as u64) as u32;
                            return Ok(SearchResult {
                                tracks,
                                total,
                                page,
                                limit,
                                source: "tx".to_string(),
                            });
                        }
                    }
                }
            }

            let payload = serde_json::json!({
                "comm": { "ct": 24, "cv": 0 },
                "toplist": {
                    "module": "musicToplist.ToplistInfoServer",
                    "method": "GetDetail",
                    "param": {
                        "topid": top_id,
                        "offset": offset,
                        "num": limit,
                        "period": period
                    }
                }
            });
            let data = self.musicu(payload).await?;
            let detail = data
                .get("toplist")
                .and_then(|r| r.get("data"))
                .unwrap_or(&Value::Null);
            let total = detail
                .get("data")
                .and_then(|d| d.get("totalNum"))
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32;
            let tracks = detail
                .get("songInfoList")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(parse_qq_track).collect())
                .unwrap_or_default();

            Ok(SearchResult {
                tracks,
                total,
                page,
                limit,
                source: "tx".to_string(),
            })
        })
    }

    fn get_hot_playlists<'a>(
        &'a self,
        page: u32,
        limit: u32,
    ) -> BoxFuture<'a, Result<Vec<PlaylistSummary>, String>> {
        Box::pin(async move {
            let payload = serde_json::json!({
                "comm": { "ct": 24, "cv": 0 },
                "playlist": {
                    "module": "playlist.HotRecommendServer",
                    "method": "get_hot_recommend",
                    "param": {
                        "async": 1,
                        "cmd": 2,
                        "page": page,
                        "page_size": limit
                    }
                }
            });
            let data = self.musicu(payload).await?;
            let v_hot = data
                .get("playlist")
                .and_then(|p| p.get("data"))
                .and_then(|d| d.get("v_hot"))
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();

            let summaries = v_hot
                .iter()
                .take(limit as usize)
                .filter_map(|item| {
                    let id = item
                        .get("content_id")
                        .and_then(|v| v.as_u64().map(|n| n.to_string()).or_else(|| v.as_str().map(str::to_string)))?;
                    let name = clean_music_text(item.get("title")?.as_str()?);
                    let creator = item
                        .get("username")
                        .and_then(|v| v.as_str())
                        .unwrap_or("QQ Music")
                        .to_string();
                    let cover_url = item
                        .get("cover")
                        .and_then(|v| v.as_str())
                        .map(str::to_string);
                    let play_count = item
                        .get("listen_num")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0);
                    Some(PlaylistSummary {
                        id,
                        source: "tx".to_string(),
                        name,
                        creator,
                        cover_url,
                        play_count,
                        track_count: 0,
                    })
                })
                .collect();

            Ok(summaries)
        })
    }

    fn get_playlist_tracks<'a>(
        &'a self,
        playlist_id: &'a str,
    ) -> BoxFuture<'a, Result<PlaylistDetail, String>> {
        Box::pin(async move {
            let disstid: u64 = playlist_id
                .parse()
                .map_err(|_| format!("Invalid QQ playlist id: {playlist_id}"))?;
            let payload = serde_json::json!({
                "comm": { "ct": 24, "cv": 0 },
                "req_0": {
                    "module": "music.srfDissInfo.aiDissInfo",
                    "method": "uniform_get_Dissinfo",
                    "param": {
                        "disstid": disstid,
                        "enc_host_uin": "",
                        "tag": 1,
                        "userinfo": 1,
                        "song_begin": 0,
                        "song_num": 100
                    }
                }
            });
            let data = self.musicu(payload).await?;
            let info = data
                .get("req_0")
                .and_then(|r| r.get("data"))
                .unwrap_or(&Value::Null);
            let dir = info.get("dirinfo").unwrap_or(&Value::Null);
            let tracks: Vec<Track> = info
                .get("songlist")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(parse_qq_track).collect())
                .unwrap_or_default();

            let summary = PlaylistSummary {
                id: playlist_id.to_string(),
                source: "tx".to_string(),
                name: dir
                    .get("title")
                    .and_then(|v| v.as_str())
                    .map(clean_music_text)
                    .unwrap_or_else(|| "QQ Playlist".to_string()),
                creator: dir
                    .get("creator")
                    .and_then(|c| c.get("nick"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("QQ Music")
                    .to_string(),
                cover_url: dir
                    .get("picurl")
                    .and_then(|v| v.as_str())
                    .map(str::to_string),
                play_count: dir.get("listennum").and_then(|v| v.as_u64()).unwrap_or(0),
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
            let songmid = track
                .extra
                .get("songmid")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(&track.id);
            let media_mid = track
                .extra
                .get("mediaMid")
                .or_else(|| track.extra.get("strMediaMid"))
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(songmid);

            // Request all candidate quality tiers in ONE batch CgiGetVkey call so when M800 (320k)
            // or F000 (flac) requires VIP, free tracks seamlessly resolve M500 (128k MP3) or C400 (M4A)!
            let tiers: &[(&str, &str, &str)] = match quality.trim().to_ascii_lowercase().as_str() {
                "flac" | "flac24bit" => &[
                    ("F000", "flac", "flac"),
                    ("M800", "mp3", "320k"),
                    ("M500", "mp3", "128k"),
                    ("C400", "m4a", "128k"),
                ],
                "320k" => &[
                    ("M800", "mp3", "320k"),
                    ("M500", "mp3", "128k"),
                    ("C400", "m4a", "128k"),
                ],
                _ => &[("M500", "mp3", "128k"), ("C400", "m4a", "128k")],
            };

            let mut filenames = Vec::with_capacity(tiers.len());
            let mut songmids = Vec::with_capacity(tiers.len());
            let mut songtypes = Vec::with_capacity(tiers.len());
            let mut tier_qualities = Vec::with_capacity(tiers.len());

            for &(prefix, ext, q_label) in tiers {
                filenames.push(format!("{prefix}{media_mid}.{ext}"));
                songmids.push(songmid);
                songtypes.push(0);
                tier_qualities.push(q_label);
            }

            let payload = serde_json::json!({
                "req_0": {
                    "module": "vkey.GetVkeyServer",
                    "method": "CgiGetVkey",
                    "param": {
                        "guid": "10000",
                        "songmid": songmids,
                        "songtype": songtypes,
                        "uin": "0",
                        "loginflag": 1,
                        "platform": "20",
                        "filename": filenames
                    }
                },
                "comm": { "uin": 0, "format": "json", "ct": 24, "cv": 0 }
            });
            let data = self.musicu(payload).await?;

            let sip = data
                .get("req_0")
                .and_then(|r| r.get("data"))
                .and_then(|d| d.get("sip"))
                .and_then(|v| v.get(0))
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("https://ws.stream.qqmusic.qq.com/");

            let midurlinfo_arr = data
                .get("req_0")
                .and_then(|r| r.get("data"))
                .and_then(|d| d.get("midurlinfo"))
                .and_then(|v| v.as_array());

            if let Some(arr) = midurlinfo_arr {
                for (idx, item) in arr.iter().enumerate() {
                    if let Some(purl) = item
                        .get("purl")
                        .and_then(|v| v.as_str())
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                    {
                        let full_url = if purl.starts_with("http://") || purl.starts_with("https://")
                        {
                            purl.to_string()
                        } else {
                            format!("{sip}{purl}")
                        };
                        let actual_q = tier_qualities.get(idx).copied().unwrap_or("128k");
                        let mut headers = HashMap::new();
                        headers.insert("Referer".to_string(), "https://y.qq.com/".to_string());
                        return Ok(ResolvedUrl {
                            url: full_url,
                            quality: actual_q.to_string(),
                            headers,
                        });
                    }
                }
            }

            Err(format!("QQ returned empty purl for {}", track.id))
        })
    }

    fn get_lyric<'a>(&'a self, track: &'a Track) -> BoxFuture<'a, Result<LyricData, String>> {
        Box::pin(async move {
            let songmid = track
                .extra
                .get("songmid")
                .and_then(|v| v.as_str())
                .unwrap_or(&track.id);

            let decode_b64_from = |obj: &Value, field: &str| -> Option<String> {
                let raw = obj.get(field).and_then(|v| v.as_str())?.trim();
                if raw.is_empty() {
                    return None;
                }
                let bytes = base64::engine::general_purpose::STANDARD.decode(raw).ok()?;
                let text = clean_music_text(&String::from_utf8_lossy(&bytes));
                let trimmed = text.trim().to_string();
                if trimmed.is_empty() { None } else { Some(trimmed) }
            };

            // 1. Prefer musicu.fcg GetPlayLyricInfo (returns full `lyric`, `trans`, and `roma`)
            let payload = serde_json::json!({
                "comm": { "ct": 24, "cv": 0 },
                "lyric": {
                    "module": "music.musichallSong.PlayLyricInfo",
                    "method": "GetPlayLyricInfo",
                    "param": {
                        "songMID": songmid,
                        "trans": 1,
                        "roma": 1
                    }
                }
            });
            if let Ok(mu_resp) = self.musicu(payload).await {
                if let Some(ldata) = mu_resp.get("lyric").and_then(|v| v.get("data")) {
                    let lyric = decode_b64_from(ldata, "lyric").unwrap_or_default();
                    if !lyric.is_empty() {
                        return Ok(LyricData {
                            lyric,
                            tlyric: decode_b64_from(ldata, "trans"),
                            rlyric: decode_b64_from(ldata, "roma"),
                        });
                    }
                }
            }

            // 2. Fallback to legacy fcg_query_lyric_new.fcg
            let url = format!(
                "https://c.y.qq.com/lyric/fcgi-bin/fcg_query_lyric_new.fcg?songmid={}&format=json&nobase64=0",
                urlencoding::encode(songmid)
            );
            let data: Value = self
                .client
                .get(&url)
                .header("Referer", "https://y.qq.com/")
                .header("User-Agent", "Mozilla/5.0")
                .timeout(Duration::from_secs(6))
                .send()
                .await
                .map_err(|e| format!("QQ lyric failed: {e}"))?
                .json()
                .await
                .map_err(|e| format!("QQ lyric JSON failed: {e}"))?;

            Ok(LyricData {
                lyric: decode_b64_from(&data, "lyric").unwrap_or_default(),
                tlyric: decode_b64_from(&data, "trans"),
                rlyric: None,
            })
        })
    }
}

fn parse_qq_track(item: &Value) -> Option<Track> {
    let songmid = item
        .get("mid")
        .or_else(|| item.get("songmid"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)?;

    let song_id = item
        .get("id")
        .or_else(|| item.get("songid"))
        .and_then(|v| {
            v.as_u64()
                .map(|n| n.to_string())
                .or_else(|| v.as_str().map(str::to_string))
        })
        .unwrap_or_else(|| songmid.clone());

    let raw_name = item
        .get("name")
        .or_else(|| item.get("title"))
        .or_else(|| item.get("songname"))
        .and_then(|v| v.as_str())?;
    let name = clean_music_text(raw_name);
    if name.is_empty() {
        return None;
    }

    let artist = item
        .get("singer")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|s| s.get("name").and_then(|n| n.as_str()))
                .map(clean_music_text)
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" / ")
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Unknown Artist".to_string());

    let album_obj = item.get("album");
    let album = album_obj
        .and_then(|a| a.get("name"))
        .and_then(|v| v.as_str())
        .or_else(|| item.get("albumname").and_then(|v| v.as_str()))
        .map(clean_music_text)
        .unwrap_or_default();

    let album_mid = album_obj
        .and_then(|a| a.get("mid"))
        .and_then(|v| v.as_str())
        .or_else(|| item.get("albummid").and_then(|v| v.as_str()))
        .unwrap_or("");

    let cover_url = if !album_mid.is_empty() {
        Some(format!(
            "https://y.gtimg.cn/music/photo_new/T002R500x500M000{album_mid}.jpg"
        ))
    } else {
        None
    };

    let duration_secs = item
        .get("interval")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);

    let file = item.get("file");
    let media_mid = file
        .and_then(|f| f.get("media_mid"))
        .and_then(|v| v.as_str())
        .or_else(|| item.get("media_mid").and_then(|v| v.as_str()))
        .or_else(|| item.get("strMediaMid").and_then(|v| v.as_str()))
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&songmid)
        .to_string();

    let size_128 = file
        .and_then(|f| f.get("size_128mp3"))
        .and_then(|v| v.as_u64())
        .or_else(|| item.get("size128").and_then(|v| v.as_u64()))
        .unwrap_or(0);
    let size_320 = file
        .and_then(|f| f.get("size_320mp3"))
        .and_then(|v| v.as_u64())
        .or_else(|| item.get("size320").and_then(|v| v.as_u64()))
        .unwrap_or(0);
    let size_flac = file
        .and_then(|f| f.get("size_flac"))
        .and_then(|v| v.as_u64())
        .or_else(|| item.get("sizeflac").and_then(|v| v.as_u64()))
        .unwrap_or(0);

    let mut qualities = vec!["128k".to_string()];
    if size_320 > 0 {
        qualities.push("320k".to_string());
    }
    if size_flac > 0 {
        qualities.push("flac".to_string());
    }

    Some(Track {
        id: songmid.clone(),
        source: "tx".to_string(),
        name,
        artist,
        album,
        duration_ms: duration_secs.saturating_mul(1000),
        cover_url,
        qualities,
        extra: serde_json::json!({
            "songId": song_id,
            "songmid": songmid,
            "mediaMid": media_mid,
            "strMediaMid": media_mid,
            "albumMid": album_mid,
            "albumId": album_mid,
            "size128": size_128,
            "size320": size_320,
            "sizeFlac": size_flac,
        }),
    })
}
