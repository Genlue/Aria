use std::collections::HashMap;
use std::time::Duration;

use serde_json::Value;

use crate::models::{
    ChartInfo, LyricData, PlaylistDetail, PlaylistSummary, SearchResult, Track,
};
use crate::sources::{clean_music_text, BoxFuture, MusicProvider, ResolvedUrl};

const KUWO_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36";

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
            let encoded_kw = urlencoding::encode(keyword);
            let endpoints = [
                format!(
                    "https://search.kuwo.cn/r.s?client=kt&all={encoded_kw}&pn={pn}&rn={limit}&uid=794762570&ver=kwplayer_ar_9.2.2.1&vipver=1&show_copyright_off=1&newver=1&ft=music&cluster=0&strategy=2012&encoding=utf8&rformat=json&vermerge=1&mobi=1&issubtitle=1"
                ),
                format!(
                    "http://kuwo.cn/search/searchMusicBykeyWord?vipver=1&client=kt&ft=music&cluster=0&strategy=2012&encoding=utf8&rformat=json&mobi=1&issubtitle=1&show_copyright_off=1&pn={pn}&rn={limit}&all={encoded_kw}"
                ),
                format!(
                    "http://search.kuwo.cn/r.s?client=kt&all={encoded_kw}&pn={pn}&rn={limit}&uid=794762570&ver=kwplayer_ar_9.2.2.1&vipver=1&show_copyright_off=1&newver=1&ft=music&cluster=0&strategy=2012&encoding=utf8&rformat=json&vermerge=1&mobi=1&issubtitle=1"
                ),
            ];

            // Race all endpoints concurrently so a slow/dropped route never blocks search
            let mut text_opt: Option<String> = None;
            for attempt in 0..2 {
                let futs: Vec<_> = endpoints
                    .iter()
                    .map(|url| {
                        let client = self.client.clone();
                        let u = url.clone();
                        Box::pin(async move {
                            let resp = client
                                .get(&u)
                                .header("User-Agent", KUWO_UA)
                                .header("Referer", "https://www.kuwo.cn/")
                                .timeout(Duration::from_secs(6))
                                .send()
                                .await
                                .map_err(|e| format!("network error: {e}"))?;
                            if !resp.status().is_success() {
                                return Err(format!("HTTP {}", resp.status()));
                            }
                            let body = resp
                                .text()
                                .await
                                .map_err(|e| format!("read error: {e}"))?;
                            if body.trim().is_empty() {
                                return Err("empty body".to_string());
                            }
                            Ok::<String, String>(body)
                        })
                    })
                    .collect();

                if let Ok((body, _rest)) = futures_util::future::select_ok(futs).await {
                    text_opt = Some(body);
                    break;
                }
                if attempt == 0 {
                    tokio::time::sleep(Duration::from_millis(250)).await;
                }
            }

            let text = text_opt.ok_or_else(|| {
                "酷我音乐搜索连接超时，请稍后重试或切换其他音源".to_string()
            })?;

            let data = parse_kuwo_json(&text)
                .map_err(|e| format!("酷我搜索结果解析失败: {e}"))?;

            let total = data
                .get("TOTAL")
                .and_then(|v| {
                    v.as_str()
                        .and_then(|s| s.parse::<u32>().ok())
                        .or_else(|| v.as_u64().map(|n| n as u32))
                })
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
                let Some(name) = item
                    .get("name")
                    .and_then(|v| v.as_str())
                    .map(clean_music_text)
                    .filter(|s| !s.is_empty())
                else {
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
                    name,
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
                .header("User-Agent", KUWO_UA)
                .timeout(Duration::from_secs(8))
                .send()
                .await
                .map_err(|_| "酷我榜单请求超时，请稍后重试".to_string())?
                .json()
                .await
                .map_err(|e| format!("酷我榜单数据解析失败: {e}"))?;

            let total = data
                .get("num")
                .and_then(|v| {
                    v.as_str()
                        .and_then(|s| s.parse::<u32>().ok())
                        .or_else(|| v.as_u64().map(|n| n as u32))
                })
                .unwrap_or(0);
            let tracks = data
                .get("musiclist")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(parse_kuwo_list_track).collect())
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
                .header("User-Agent", KUWO_UA)
                .timeout(Duration::from_secs(8))
                .send()
                .await
                .map_err(|_| "酷我热门歌单请求超时，请稍后重试".to_string())?
                .json()
                .await
                .map_err(|e| format!("酷我热门歌单解析失败: {e}"))?;

            let playlists = data
                .get("data")
                .and_then(|d| d.get("data"))
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|item| {
                            let id = item
                                .get("id")
                                .and_then(|v| {
                                    v.as_str()
                                        .map(str::to_string)
                                        .or_else(|| v.as_u64().map(|n| n.to_string()))
                                })?;
                            let name = clean_music_text(item.get("name")?.as_str()?);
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
                .header("User-Agent", KUWO_UA)
                .timeout(Duration::from_secs(8))
                .send()
                .await
                .map_err(|_| "酷我歌单详情请求超时，请稍后重试".to_string())?
                .json()
                .await
                .map_err(|e| format!("酷我歌单详情解析失败: {e}"))?;

            let tracks: Vec<Track> = data
                .get("musiclist")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(parse_kuwo_list_track).collect())
                .unwrap_or_default();

            let summary = PlaylistSummary {
                id: playlist_id.to_string(),
                source: "kw".to_string(),
                name: data
                    .get("title")
                    .and_then(|v| v.as_str())
                    .map(clean_music_text)
                    .unwrap_or_else(|| "Kuwo Playlist".to_string()),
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
            let tiers: &[(&str, &str)] = match quality.trim().to_ascii_lowercase().as_str() {
                "flac" | "flac24bit" => &[
                    ("2000kflac", "flac"),
                    ("320kmp3", "320k"),
                    ("128kmp3", "128k"),
                ],
                "320k" => &[("320kmp3", "320k"), ("128kmp3", "128k")],
                _ => &[("128kmp3", "128k")],
            };

            let target_rid = track.id.strip_prefix("MUSIC_").unwrap_or(&track.id).trim();
            let min_valid_secs = if track.duration_ms > 0 && track.duration_ms < 35_000 {
                5
            } else {
                30
            };

            for &(br, q_label) in tiers {
                let nmobi_url = format!(
                    "https://nmobi.kuwo.cn/mobi.s?f=web&source=kwplayercar_ar_6.0.0.9_apk_keluze.apk&from=pc&type=convert_url_with_sign&br={}&rid={}",
                    br,
                    urlencoding::encode(target_rid)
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
                        let d = json.get("data").unwrap_or(&Value::Null);
                        let duration = d.get("duration").and_then(|v| v.as_u64()).unwrap_or(0);
                        let bitrate = d.get("bitrate").and_then(|v| v.as_u64()).unwrap_or(0);
                        let resp_rid = d
                            .get("rid")
                            .and_then(|v| {
                                v.as_u64()
                                    .map(|n| n.to_string())
                                    .or_else(|| v.as_str().map(str::to_string))
                            })
                            .unwrap_or_default();

                        // Critical validation: when Kuwo blocks a VIP song, nmobi returns a different
                        // stub rid (e.g. 260839262) with duration=11 and bitrate=1.
                        let rid_matches = resp_rid.is_empty() || resp_rid == target_rid;
                        if rid_matches && duration >= min_valid_secs && bitrate > 1 {
                            if let Some(u) = d
                                .get("url")
                                .and_then(|v| v.as_str())
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                            {
                                let actual_q = if bitrate >= 1000 || u.contains(".flac") {
                                    "flac"
                                } else if bitrate >= 250 {
                                    "320k"
                                } else {
                                    q_label
                                };
                                return Ok(ResolvedUrl {
                                    url: u.to_string(),
                                    quality: actual_q.to_string(),
                                    headers: HashMap::new(),
                                });
                            }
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
                .header("User-Agent", KUWO_UA)
                .timeout(Duration::from_secs(8))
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

            let entries: Vec<(f64, String)> = lines
                .iter()
                .map(|item| {
                    let sec: f64 = item
                        .get("time")
                        .and_then(|v| v.as_str().and_then(|s| s.parse().ok()).or_else(|| v.as_f64()))
                        .unwrap_or(0.0)
                        .max(0.0);
                    let text = item
                        .get("lineLyric")
                        .and_then(|v| v.as_str())
                        .map(clean_music_text)
                        .unwrap_or_default();
                    (sec, text)
                })
                .collect();

            Ok(parse_kuwo_lrclist(&entries))
        })
    }
}

fn format_lrc_time(sec: f64) -> String {
    let sec = sec.max(0.0);
    let total_cs = (sec * 100.0).round() as u64;
    let mins = total_cs / 6000;
    let rem_cs = total_cs % 6000;
    let secs = rem_cs / 100;
    let cs = rem_cs % 100;
    format!("[{mins:02}:{secs:02}.{cs:02}]")
}

/// Split Kuwo `lrclist` into `lyric` and optional `tlyric`.
/// Kuwo bilingual lyrics interleave `[t_k] orig_k`, `[t_{k+1}] trans_k`, `[t_{k+1}] orig_{k+1}`
/// (or consecutive pairs sharing the same timestamp).
pub(crate) fn parse_kuwo_lrclist(entries: &[(f64, String)]) -> LyricData {
    let mut even_pair_same = 0usize;
    let mut odd_pair_same = 0usize;
    for k in 0..(entries.len() / 2) {
        let i = k * 2;
        if (entries[i].0 - entries[i + 1].0).abs() <= 0.02 {
            even_pair_same += 1;
        }
        if i + 2 < entries.len() && (entries[i + 1].0 - entries[i + 2].0).abs() <= 0.02 {
            odd_pair_same += 1;
        }
    }

    let is_bilingual = entries.len() >= 6 && (odd_pair_same >= 3 || even_pair_same >= 3);

    if is_bilingual {
        let mut lrc = String::new();
        let mut tlrc = String::new();
        let mut has_trans = false;
        let mut i = 0;
        while i + 1 < entries.len() {
            let (orig_t, ref orig_text) = entries[i];
            let (_trans_t, ref trans_text) = entries[i + 1];
            let ts = format_lrc_time(orig_t);
            let orig_trimmed = orig_text.trim();
            let trans_trimmed = trans_text.trim();
            if !orig_trimmed.is_empty() {
                lrc.push_str(&format!("{ts}{orig_trimmed}\n"));
            }
            if !trans_trimmed.is_empty() {
                tlrc.push_str(&format!("{ts}{trans_trimmed}\n"));
                has_trans = true;
            }
            i += 2;
        }
        if i < entries.len() {
            let (t, ref text) = entries[i];
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                lrc.push_str(&format!("{}{trimmed}\n", format_lrc_time(t)));
            }
        }
        return LyricData {
            lyric: lrc,
            tlyric: if has_trans { Some(tlrc) } else { None },
            rlyric: None,
        };
    }

    let mut lrc = String::new();
    for (sec, text) in entries {
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            lrc.push_str(&format!("{}{trimmed}\n", format_lrc_time(*sec)));
        }
    }
    LyricData {
        lyric: lrc,
        tlyric: None,
        rlyric: None,
    }
}

/// Safely parse Kuwo responses that may use single-quoted JSON strings (`{'KEY':'VAL'}`)
/// without corrupting apostrophes (like `Don't`) or unescaped double quotes inside values.
fn parse_kuwo_json(raw: &str) -> Result<Value, serde_json::Error> {
    if let Ok(v) = serde_json::from_str::<Value>(raw) {
        return Ok(v);
    }
    let normalized = convert_kuwo_single_quote_json(raw);
    serde_json::from_str::<Value>(&normalized)
}

fn convert_kuwo_single_quote_json(raw: &str) -> String {
    let chars: Vec<char> = raw.chars().collect();
    let len = chars.len();
    let mut out = String::with_capacity(raw.len() + 64);
    let mut in_single = false;
    let mut in_double = false;
    let mut i = 0;

    while i < len {
        let c = chars[i];
        if c == '\\' && i + 1 < len {
            let next = chars[i + 1];
            if in_single && next == '\'' {
                out.push('\'');
            } else {
                out.push('\\');
                out.push(next);
            }
            i += 2;
            continue;
        }

        if !in_single && !in_double {
            if c == '\'' {
                in_single = true;
                out.push('"');
            } else if c == '"' {
                in_double = true;
                out.push('"');
            } else {
                out.push(c);
            }
        } else if in_double {
            if c == '"' {
                in_double = false;
            }
            out.push(c);
        } else {
            // Inside single-quoted string
            if c == '"' {
                out.push('\\');
                out.push('"');
            } else if c == '\'' {
                // Only treat `'` as closing delimiter if followed by JSON structural token (:, }, ], ,)
                let mut j = i + 1;
                while j < len && chars[j].is_whitespace() {
                    j += 1;
                }
                let is_closing = j >= len || matches!(chars[j], ':' | ',' | '}' | ']');
                if is_closing {
                    in_single = false;
                    out.push('"');
                } else {
                    out.push('\'');
                }
            } else if c == '\n' {
                out.push_str("\\n");
            } else if c == '\r' {
                out.push_str("\\r");
            } else if c == '\t' {
                out.push_str("\\t");
            } else {
                out.push(c);
            }
        }
        i += 1;
    }

    out
}

fn normalize_kuwo_artist(raw: &str) -> String {
    let cleaned = clean_music_text(raw);
    if cleaned.is_empty() {
        return "Unknown Artist".to_string();
    }
    if cleaned.contains('&') && !cleaned.contains(" & ") {
        cleaned
            .split('&')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" / ")
    } else {
        cleaned
    }
}

fn parse_kuwo_qualities(minfo: &str) -> Vec<String> {
    let mut qualities = vec!["128k".to_string()];
    let lower = minfo.to_ascii_lowercase();
    if lower.is_empty() || lower.contains("320k") || lower.contains("bitrate:320") {
        qualities.push("320k".to_string());
    }
    if lower.contains("flac") || lower.contains("bitrate:2000") {
        qualities.push("flac".to_string());
    }
    qualities
}

fn parse_kuwo_search_track(item: &Value) -> Option<Track> {
    let raw_id = item.get("MUSICRID")?.as_str()?;
    let id = raw_id.strip_prefix("MUSIC_").unwrap_or(raw_id).trim().to_string();
    if id.is_empty() {
        return None;
    }
    let name = clean_music_text(item.get("SONGNAME")?.as_str()?);
    if name.is_empty() {
        return None;
    }
    let artist = item
        .get("ARTIST")
        .and_then(|v| v.as_str())
        .map(normalize_kuwo_artist)
        .unwrap_or_else(|| "Unknown Artist".to_string());
    let album = item
        .get("ALBUM")
        .and_then(|v| v.as_str())
        .map(clean_music_text)
        .unwrap_or_default();
    let album_id = item
        .get("ALBUMID")
        .and_then(|v| {
            v.as_str()
                .map(str::to_string)
                .or_else(|| v.as_u64().map(|n| n.to_string()))
        })
        .unwrap_or_default();
    let duration_secs = item
        .get("DURATION")
        .and_then(|v| {
            v.as_str()
                .and_then(|s| s.parse::<u64>().ok())
                .or_else(|| v.as_u64())
        })
        .unwrap_or(0);

    let cover_url = item
        .get("hts_MVPIC")
        .or_else(|| item.get("web_albumpic_short"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            if s.starts_with("http") {
                s.replace("http://", "https://")
            } else {
                format!("https://img1.kuwo.cn/star/albumcover/{s}")
            }
        });

    let minfo = item
        .get("MINFO")
        .or_else(|| item.get("N_MINFO"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let qualities = parse_kuwo_qualities(minfo);

    Some(Track {
        id: id.clone(),
        source: "kw".to_string(),
        name,
        artist,
        album,
        duration_ms: duration_secs.saturating_mul(1000),
        cover_url,
        qualities,
        extra: serde_json::json!({
            "songId": id,
            "songmid": id,
            "albumId": album_id,
        }),
    })
}

fn parse_kuwo_list_track(item: &Value) -> Option<Track> {
    let raw_id = item
        .get("id")
        .or_else(|| item.get("musicrid"))
        .and_then(|v| {
            v.as_str()
                .map(str::to_string)
                .or_else(|| v.as_u64().map(|n| n.to_string()))
        })?;
    let id = raw_id.strip_prefix("MUSIC_").unwrap_or(&raw_id).trim().to_string();
    if id.is_empty() {
        return None;
    }
    let name = clean_music_text(item.get("name")?.as_str()?);
    if name.is_empty() {
        return None;
    }
    let artist = item
        .get("artist")
        .and_then(|v| v.as_str())
        .map(normalize_kuwo_artist)
        .unwrap_or_else(|| "Unknown Artist".to_string());
    let album = item
        .get("album")
        .and_then(|v| v.as_str())
        .map(clean_music_text)
        .unwrap_or_default();
    let album_id = item
        .get("albumid")
        .and_then(|v| {
            v.as_str()
                .map(str::to_string)
                .or_else(|| v.as_u64().map(|n| n.to_string()))
        })
        .unwrap_or_default();
    let duration_ms = item
        .get("duration")
        .and_then(|v| {
            v.as_str()
                .and_then(|s| s.parse::<u64>().ok())
                .or_else(|| v.as_u64())
        })
        .unwrap_or(0)
        .saturating_mul(1000);

    let cover_url = item
        .get("img")
        .or_else(|| item.get("pic"))
        .or_else(|| item.get("albumpic"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.replace("http://", "https://"));

    let minfo = item
        .get("n_minfo")
        .or_else(|| item.get("minfo"))
        .or_else(|| item.get("N_MINFO"))
        .or_else(|| item.get("MINFO"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let qualities = parse_kuwo_qualities(minfo);

    Some(Track {
        id: id.clone(),
        source: "kw".to_string(),
        name,
        artist,
        album,
        duration_ms,
        cover_url,
        qualities,
        extra: serde_json::json!({
            "songId": id,
            "songmid": id,
            "albumId": album_id,
        }),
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
