use std::collections::HashMap;
use std::time::Duration;

use serde_json::Value;

use crate::models::{
    ChartInfo, LyricData, PlaylistDetail, PlaylistSummary, SearchResult, Track,
};
use crate::sources::{BoxFuture, MusicProvider, ResolvedUrl};

#[derive(Clone)]
pub struct KuwoProvider {
    client: reqwest::Client,
}

impl KuwoProvider {
    pub fn new(client: reqwest::Client) -> Self {
        Self { client }
    }
}

impl MusicProvider for KuwoProvider {
    fn id(&self) -> &'static str {
        "kw"
    }

    fn search<'a>(
        &'a self,
        keyword: &'a str,
        page: u32,
        limit: u32,
    ) -> BoxFuture<'a, Result<SearchResult, String>> {
        Box::pin(async move {
            let pn = page.saturating_sub(1);
            let url = format!(
                "http://search.kuwo.cn/r.s?client=kt&all={}&pn={}&rn={}&uid=794762570&ver=kwplayer_ar_9.2.2.1&vipver=1&show_copyright_off=1&newver=1&ft=music&cluster=0&strategy=2012&encoding=utf8&rformat=json&vermerge=1&mobi=1&issubtitle=1",
                urlencoding::encode(keyword),
                pn,
                limit
            );
            let text = self
                .client
                .get(&url)
                .header("User-Agent", "Mozilla/5.0")
                .timeout(Duration::from_secs(4))
                .send()
                .await
                .map_err(|e| format!("Kuwo search failed: {e}"))?
                .text()
                .await
                .map_err(|e| format!("Kuwo search text failed: {e}"))?;

            let fixed = text.replace('\'', "\"");
            let data: Value = serde_json::from_str(&fixed)
                .map_err(|e| format!("Kuwo search JSON failed: {e}"))?;

            let total = data
                .get("TOTAL")
                .and_then(|v| v.as_str().and_then(|s| s.parse::<u32>().ok()).or_else(|| v.as_u64().map(|n| n as u32)))
                .unwrap_or(0);

            let tracks = data
                .get("abslist")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(parse_kuwo_search_track).collect())
                .unwrap_or_default();

            Ok(SearchResult {
                tracks,
                total,
                page,
                limit,
                source: "kw".to_string(),
            })
        })
    }

    fn get_charts<'a>(&'a self) -> BoxFuture<'a, Result<Vec<ChartInfo>, String>> {
        Box::pin(async move {
            let url = "http://wapi.kuwo.cn/api/pc/bang/list";
            let data: Value = match self
                .client
                .get(url)
                .header(
                    "User-Agent",
                    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36",
                )
                .timeout(Duration::from_secs(7))
                .send()
                .await
            {
                Ok(resp) => resp
                    .json()
                    .await
                    .map_err(|e| format!("Kuwo charts JSON failed: {e}"))?,
                Err(_) => return Ok(default_kuwo_charts()),
            };

            let mut charts = Vec::new();
            let mut items: Vec<&Value> = Vec::new();
            if let Some(list) = data.get("list").and_then(|v| v.as_array()) {
                items.extend(list.iter());
            }
            if let Some(groups) = data.get("child").and_then(|v| v.as_array()) {
                for g in groups {
                    if let Some(children) = g.get("child").and_then(|v| v.as_array()) {
                        items.extend(children.iter());
                    } else {
                        items.push(g);
                    }
                }
            }

            for item in items {
                let Some(id) = item
                    .get("sourceid")
                    .or_else(|| item.get("id"))
                    .and_then(|v| {
                        v.as_str()
                            .filter(|s| !s.is_empty())
                            .map(str::to_string)
                            .or_else(|| v.as_u64().map(|n| n.to_string()))
                    })
                else {
                    continue;
                };
                let Some(name) = item.get("name").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) else {
                    continue;
                };
                let description = item
                    .get("intro")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let cover_url = item
                    .get("pic")
                    .or_else(|| item.get("pic2"))
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .map(|s| s.replace("http://", "https://"));
                let update_freq = item
                    .get("pub")
                    .or_else(|| item.get("pubTime"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                charts.push(ChartInfo {
                    id,
                    source: "kw".to_string(),
                    name: name.to_string(),
                    description,
                    cover_url,
                    update_freq,
                });
                if charts.len() >= 24 {
                    break;
                }
            }

            if charts.is_empty() {
                return Ok(default_kuwo_charts());
            }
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
            let pn = page.saturating_sub(1);
            let url = format!(
                "http://kbangserver.kuwo.cn/ksong.s?from=pc&fmt=json&pn={}&rn={}&type=bang&data=content&id={}&show_copyright_off=0&pcmp4=1&isbang=1",
                pn,
                limit,
                urlencoding::encode(chart_id)
            );
            let data: Value = self
                .client
                .get(&url)
                .header("User-Agent", "Mozilla/5.0")
                .timeout(Duration::from_secs(4))
                .send()
                .await
                .map_err(|e| format!("Kuwo chart tracks failed: {e}"))?
                .json()
                .await
                .map_err(|e| format!("Kuwo chart tracks JSON failed: {e}"))?;

            let total = data
                .get("num")
                .and_then(|v| v.as_str().and_then(|s| s.parse::<u32>().ok()).or_else(|| v.as_u64().map(|n| n as u32)))
                .unwrap_or(0);
            let tracks = data
                .get("musiclist")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|item| {
                            let id = item
                                .get("id")
                                .and_then(|v| v.as_str().map(str::to_string).or_else(|| v.as_u64().map(|n| n.to_string())))?;
                            let name = item.get("name")?.as_str()?.to_string();
                            let artist = item
                                .get("artist")
                                .and_then(|v| v.as_str())
                                .unwrap_or("Unknown Artist")
                                .to_string();
                            let album = item
                                .get("album")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string();
                            let duration_ms = item
                                .get("duration")
                                .and_then(|v| v.as_str().and_then(|s| s.parse::<u64>().ok()).or_else(|| v.as_u64()))
                                .unwrap_or(0)
                                .saturating_mul(1000);
                            Some(Track {
                                id,
                                source: "kw".to_string(),
                                name,
                                artist,
                                album,
                                duration_ms,
                                cover_url: None,
                                qualities: vec!["128k".to_string(), "320k".to_string()],
                                extra: serde_json::Value::Null,
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();

            Ok(SearchResult {
                tracks,
                total,
                page,
                limit,
                source: "kw".to_string(),
            })
        })
    }

    fn get_hot_playlists<'a>(
        &'a self,
        page: u32,
        limit: u32,
    ) -> BoxFuture<'a, Result<Vec<PlaylistSummary>, String>> {
        Box::pin(async move {
            let pn = page.saturating_sub(1);
            let url = format!(
                "http://wapi.kuwo.cn/api/pc/classify/playlist/getRcmPlayList?loginUid=0&loginSid=0&appUid=76039576&&pn={}&rn={}&order=hot",
                pn, limit
            );
            let data: Value = self
                .client
                .get(&url)
                .header("User-Agent", "Mozilla/5.0")
                .timeout(Duration::from_secs(4))
                .send()
                .await
                .map_err(|e| format!("Kuwo hot playlists failed: {e}"))?
                .json()
                .await
                .map_err(|e| format!("Kuwo hot playlists JSON failed: {e}"))?;

            let playlists = data
                .get("data")
                .and_then(|d| d.get("data"))
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|item| {
                            let id = item
                                .get("id")
                                .and_then(|v| v.as_str().map(str::to_string).or_else(|| v.as_u64().map(|n| n.to_string())))?;
                            let name = item.get("name")?.as_str()?.to_string();
                            let creator = item
                                .get("uname")
                                .and_then(|v| v.as_str())
                                .unwrap_or("Kuwo")
                                .to_string();
                            let cover_url = item
                                .get("img")
                                .and_then(|v| v.as_str())
                                .map(str::to_string);
                            let play_count = item
                                .get("listencnt")
                                .and_then(|v| v.as_u64())
                                .unwrap_or(0);
                            let track_count = item
                                .get("total")
                                .and_then(|v| v.as_u64())
                                .unwrap_or(0) as u32;
                            Some(PlaylistSummary {
                                id,
                                source: "kw".to_string(),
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
                "http://nplserver.kuwo.cn/pl.svc?op=getlistinfo&pid={}&pn=0&rn=100&encode=utf8&keyset=pl2012&identity=kuwo&pcmp4=1&vipver=MUSIC_9.0.5.0_W1&newver=1",
                urlencoding::encode(playlist_id)
            );
            let data: Value = self
                .client
                .get(&url)
                .header("User-Agent", "Mozilla/5.0")
                .timeout(Duration::from_secs(4))
                .send()
                .await
                .map_err(|e| format!("Kuwo playlist detail failed: {e}"))?
                .json()
                .await
                .map_err(|e| format!("Kuwo playlist detail JSON failed: {e}"))?;

            let tracks: Vec<Track> = data
                .get("musiclist")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|item| {
                            let id = item
                                .get("id")
                                .and_then(|v| v.as_str().map(str::to_string).or_else(|| v.as_u64().map(|n| n.to_string())))?;
                            let name = item.get("name")?.as_str()?.to_string();
                            let artist = item
                                .get("artist")
                                .and_then(|v| v.as_str())
                                .unwrap_or("Unknown Artist")
                                .to_string();
                            let album = item
                                .get("album")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string();
                            let duration_ms = item
                                .get("duration")
                                .and_then(|v| v.as_str().and_then(|s| s.parse::<u64>().ok()).or_else(|| v.as_u64()))
                                .unwrap_or(0)
                                .saturating_mul(1000);
                            Some(Track {
                                id,
                                source: "kw".to_string(),
                                name,
                                artist,
                                album,
                                duration_ms,
                                cover_url: None,
                                qualities: vec!["128k".to_string(), "320k".to_string()],
                                extra: serde_json::Value::Null,
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();

            let summary = PlaylistSummary {
                id: playlist_id.to_string(),
                source: "kw".to_string(),
                name: data
                    .get("title")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Kuwo Playlist")
                    .to_string(),
                creator: data
                    .get("uname")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Kuwo")
                    .to_string(),
                cover_url: data
                    .get("pic")
                    .and_then(|v| v.as_str())
                    .map(str::to_string),
                play_count: data.get("playnum").and_then(|v| v.as_u64()).unwrap_or(0),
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
            let br = match quality.trim().to_ascii_lowercase().as_str() {
                "128k" => "128kmp3",
                "flac" | "flac24bit" => "2000kflac",
                _ => "320kmp3",
            };
            // Primary verified live Kuwo resolver: nmobi.kuwo.cn
            let nmobi_url = format!(
                "https://nmobi.kuwo.cn/mobi.s?f=web&source=kwplayercar_ar_6.0.0.9_apk_keluze.apk&from=pc&type=convert_url_with_sign&br={}&rid={}",
                br,
                urlencoding::encode(&track.id)
            );
            if let Ok(resp) = self
                .client
                .get(&nmobi_url)
                .header("User-Agent", "okhttp/3.10.0")
                .timeout(Duration::from_secs(5))
                .send()
                .await
            {
                if let Ok(json) = resp.json::<Value>().await {
                    let duration = json
                        .get("data")
                        .and_then(|d| d.get("duration"))
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0);
                    let bitrate = json
                        .get("data")
                        .and_then(|d| d.get("bitrate"))
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0);
                    // Skip stub/preview responses (duration <= 15s and bitrate <= 1) so cross-source fallback engages
                    if duration > 15 && bitrate > 1 {
                        if let Some(u) = json
                            .get("data")
                            .and_then(|d| d.get("url"))
                            .and_then(|v| v.as_str())
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                        {
                            return Ok(ResolvedUrl {
                                url: u.to_string(),
                                quality: quality.to_string(),
                                headers: HashMap::new(),
                            });
                        }
                    }
                }
            }

            Err(format!("Kuwo returned no full playable URL for {}", track.id))
        })
    }

    fn get_lyric<'a>(&'a self, track: &'a Track) -> BoxFuture<'a, Result<LyricData, String>> {
        Box::pin(async move {
            let url = format!(
                "https://m.kuwo.cn/newh5/singles/songinfoandlrc?musicId={}",
                urlencoding::encode(&track.id)
            );
            let data: Value = self
                .client
                .get(&url)
                .header("User-Agent", "Mozilla/5.0")
                .timeout(Duration::from_secs(4))
                .send()
                .await
                .map_err(|e| format!("Kuwo lyric failed: {e}"))?
                .json()
                .await
                .map_err(|e| format!("Kuwo lyric JSON failed: {e}"))?;

            let lines = data
                .get("data")
                .and_then(|d| d.get("lrclist"))
                .and_then(|v| v.as_array())
                .ok_or_else(|| "Kuwo lyric missing lrclist".to_string())?;

            let mut lrc = String::new();
            for item in lines {
                let sec: f64 = item
                    .get("time")
                    .and_then(|v| v.as_str().and_then(|s| s.parse().ok()).or_else(|| v.as_f64()))
                    .unwrap_or(0.0);
                let text = item.get("lineLyric").and_then(|v| v.as_str()).unwrap_or("");
                let mins = (sec / 60.0).floor() as u64;
                let rem = sec - (mins as f64 * 60.0);
                lrc.push_str(&format!("[{:02}:{:05.2}]{}\n", mins, rem, text));
            }

            Ok(LyricData {
                lyric: lrc,
                tlyric: None,
                rlyric: None,
            })
        })
    }
}

fn parse_kuwo_search_track(item: &Value) -> Option<Track> {
    let raw_id = item.get("MUSICRID")?.as_str()?;
    let id = raw_id.strip_prefix("MUSIC_").unwrap_or(raw_id).to_string();
    let name = item.get("SONGNAME")?.as_str()?.to_string();
    let artist = item
        .get("ARTIST")
        .and_then(|v| v.as_str())
        .unwrap_or("Unknown Artist")
        .to_string();
    let album = item
        .get("ALBUM")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let duration_secs = item
        .get("DURATION")
        .and_then(|v| v.as_str().and_then(|s| s.parse::<u64>().ok()).or_else(|| v.as_u64()))
        .unwrap_or(0);

    let cover_url = item
        .get("hts_MVPIC")
        .or_else(|| item.get("web_albumpic_short"))
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(|s| {
            if s.starts_with("http") {
                s.to_string()
            } else {
                format!("https://img1.kuwo.cn/star/albumcover/{s}")
            }
        });

    Some(Track {
        id,
        source: "kw".to_string(),
        name,
        artist,
        album,
        duration_ms: duration_secs.saturating_mul(1000),
        cover_url,
        qualities: vec!["128k".to_string(), "320k".to_string(), "flac".to_string()],
        extra: serde_json::Value::Null,
    })
}

fn default_kuwo_charts() -> Vec<ChartInfo> {
    [
        ("16", "酷我热歌榜"),
        ("93", "酷我飙升榜"),
        ("17", "酷我新歌榜"),
        ("158", "短视频酷我排行榜"),
        ("26", "经典怀旧榜"),
        ("64", "影视金曲榜"),
    ]
    .into_iter()
    .map(|(id, name)| ChartInfo {
        id: id.to_string(),
        source: "kw".to_string(),
        name: name.to_string(),
        description: String::new(),
        cover_url: None,
        update_freq: "每日更新".to_string(),
    })
    .collect()
}
