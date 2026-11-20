pub mod kugou;
pub mod kuwo;
pub mod netease;
pub mod qq;

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use crate::audio_proxy::AudioProxy;
use crate::models::{
    ChartInfo, LyricData, PlaylistDetail, PlaylistSummary, SearchResult, StreamInfo, Track,
};

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Clone)]
pub struct ResolvedUrl {
    pub url: String,
    pub quality: String,
    pub headers: HashMap<String, String>,
}

pub trait MusicProvider: Send + Sync {
    fn id(&self) -> &'static str;

    fn search<'a>(
        &'a self,
        keyword: &'a str,
        page: u32,
        limit: u32,
    ) -> BoxFuture<'a, Result<SearchResult, String>>;

    fn get_charts<'a>(&'a self) -> BoxFuture<'a, Result<Vec<ChartInfo>, String>>;

    fn get_chart_tracks<'a>(
        &'a self,
        chart_id: &'a str,
        page: u32,
        limit: u32,
    ) -> BoxFuture<'a, Result<SearchResult, String>>;

    fn get_hot_playlists<'a>(
        &'a self,
        page: u32,
        limit: u32,
    ) -> BoxFuture<'a, Result<Vec<PlaylistSummary>, String>>;

    fn get_playlist_tracks<'a>(
        &'a self,
        playlist_id: &'a str,
    ) -> BoxFuture<'a, Result<PlaylistDetail, String>>;

    fn get_url<'a>(
        &'a self,
        track: &'a Track,
        quality: &'a str,
    ) -> BoxFuture<'a, Result<ResolvedUrl, String>>;

    fn get_lyric<'a>(&'a self, track: &'a Track) -> BoxFuture<'a, Result<LyricData, String>>;
}

#[derive(Clone)]
pub struct MusicEngine {
    client: reqwest::Client,
    wy: Arc<netease::NeteaseProvider>,
    kw: Arc<kuwo::KuwoProvider>,
    kg: Arc<kugou::KugouProvider>,
    tx: Arc<qq::QqProvider>,
}

impl MusicEngine {
    pub fn new() -> Result<Self, String> {
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::limited(10))
            .connect_timeout(Duration::from_secs(6))
            .timeout(Duration::from_secs(12))
            .build()
            .map_err(|e| format!("Failed to build music HTTP client: {e}"))?;

        Ok(Self {
            client: client.clone(),
            wy: Arc::new(netease::NeteaseProvider::new(client.clone())),
            kw: Arc::new(kuwo::KuwoProvider::new(client.clone())),
            kg: Arc::new(kugou::KugouProvider::new(client.clone())),
            tx: Arc::new(qq::QqProvider::new(client)),
        })
    }

    fn provider(&self, source: &str) -> Option<Arc<dyn MusicProvider>> {
        match source.trim().to_ascii_lowercase().as_str() {
            "wy" | "netease" => Some(self.wy.clone()),
            "kw" | "kuwo" => Some(self.kw.clone()),
            "kg" | "kugou" => Some(self.kg.clone()),
            "tx" | "qq" => Some(self.tx.clone()),
            _ => None,
        }
    }

    fn all_providers(&self) -> [Arc<dyn MusicProvider>; 4] {
        [
            self.wy.clone(),
            self.kw.clone(),
            self.kg.clone(),
            self.tx.clone(),
        ]
    }

    pub async fn search(
        &self,
        source: &str,
        keyword: &str,
        page: u32,
        limit: u32,
    ) -> Result<SearchResult, String> {
        let kw = keyword.trim();
        if kw.is_empty() {
            return Ok(SearchResult {
                tracks: Vec::new(),
                total: 0,
                page,
                limit,
                source: source.to_string(),
            });
        }

        if let Some(p) = self.provider(source) {
            return p.search(kw, page, limit).await;
        }

        // Aggregated search across all sources
        let per_source = (limit / 2).clamp(10, 30);
        let (r_wy, r_kw, r_kg, r_tx) = tokio::join!(
            self.wy.search(kw, page, per_source),
            self.kw.search(kw, page, per_source),
            self.kg.search(kw, page, per_source),
            self.tx.search(kw, page, per_source),
        );

        let mut lists = Vec::new();
        let mut total = 0u32;
        let mut errors = Vec::new();

        for res in [r_wy, r_kw, r_kg, r_tx] {
            match res {
                Ok(sr) => {
                    total = total.saturating_add(sr.total);
                    if !sr.tracks.is_empty() {
                        lists.push(sr.tracks);
                    }
                }
                Err(e) => errors.push(e),
            }
        }

        if lists.is_empty() && !errors.is_empty() {
            return Err(errors.join("; "));
        }

        let merged = interleave_and_dedup(lists, limit as usize);
        Ok(SearchResult {
            tracks: merged,
            total,
            page,
            limit,
            source: "all".to_string(),
        })
    }

    pub async fn get_charts(&self, source: &str) -> Result<Vec<ChartInfo>, String> {
        if let Some(p) = self.provider(source) {
            return p.get_charts().await;
        }

        let (r_wy, r_kw, r_kg, r_tx) = tokio::join!(
            self.wy.get_charts(),
            self.kw.get_charts(),
            self.kg.get_charts(),
            self.tx.get_charts(),
        );

        let mut charts = Vec::new();
        let mut errors = Vec::new();
        for res in [r_wy, r_kw, r_kg, r_tx] {
            match res {
                Ok(list) => charts.extend(list),
                Err(e) => errors.push(e),
            }
        }
        if charts.is_empty() && !errors.is_empty() {
            return Err(errors.join("; "));
        }
        Ok(charts)
    }

    pub async fn get_chart_tracks(
        &self,
        source: &str,
        chart_id: &str,
        page: u32,
        limit: u32,
    ) -> Result<SearchResult, String> {
        let p = self
            .provider(source)
            .ok_or_else(|| format!("Unknown source for chart tracks: {source}"))?;
        p.get_chart_tracks(chart_id, page, limit).await
    }

    pub async fn get_hot_playlists(
        &self,
        source: &str,
        page: u32,
        limit: u32,
    ) -> Result<Vec<PlaylistSummary>, String> {
        if let Some(p) = self.provider(source) {
            return p.get_hot_playlists(page, limit).await;
        }

        let per_source = (limit / 2).clamp(6, 20);
        let (r_wy, r_kw, r_kg, r_tx) = tokio::join!(
            self.wy.get_hot_playlists(page, per_source),
            self.kw.get_hot_playlists(page, per_source),
            self.kg.get_hot_playlists(page, per_source),
            self.tx.get_hot_playlists(page, per_source),
        );

        let mut lists = Vec::new();
        let mut errors = Vec::new();
        for res in [r_wy, r_kw, r_kg, r_tx] {
            match res {
                Ok(list) if !list.is_empty() => lists.push(list),
                Ok(_) => {}
                Err(e) => errors.push(e),
            }
        }
        if lists.is_empty() && !errors.is_empty() {
            return Err(errors.join("; "));
        }

        let mut merged = Vec::new();
        let max_len = lists.iter().map(|l| l.len()).max().unwrap_or(0);
        for idx in 0..max_len {
            for list in &lists {
                if let Some(item) = list.get(idx) {
                    merged.push(item.clone());
                    if merged.len() >= limit as usize {
                        return Ok(merged);
                    }
                }
            }
        }
        Ok(merged)
    }

    pub async fn get_playlist_tracks(
        &self,
        source: &str,
        playlist_id: &str,
    ) -> Result<PlaylistDetail, String> {
        let p = self
            .provider(source)
            .ok_or_else(|| format!("Unknown source for playlist: {source}"))?;
        p.get_playlist_tracks(playlist_id).await
    }

    pub async fn get_url(
        &self,
        track: &Track,
        quality: &str,
        proxy: &AudioProxy,
    ) -> Result<StreamInfo, String> {
        if track.source == "local" {
            let local_url = track
                .extra
                .get("filePath")
                .and_then(|v| v.as_str())
                .unwrap_or(&track.id)
                .to_string();
            let proxy_url = proxy.register(local_url.clone(), HashMap::new()).await;
            return Ok(StreamInfo {
                url: local_url,
                proxy_url,
                quality: track
                    .qualities
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "320k".to_string()),
                source: "local".to_string(),
                headers: HashMap::new(),
            });
        }

        let mut errors = Vec::new();

        // 1. Try native source first
        if let Some(p) = self.provider(&track.source) {
            match p.get_url(track, quality).await {
                Ok(resolved) if !resolved.url.trim().is_empty() => {
                    let proxy_url = proxy
                        .register(resolved.url.clone(), resolved.headers.clone())
                        .await;
                    return Ok(StreamInfo {
                        url: resolved.url,
                        proxy_url,
                        quality: resolved.quality,
                        source: p.id().to_string(),
                        headers: resolved.headers,
                    });
                }
                Ok(_) => errors.push(format!("{}: empty stream URL", p.id())),
                Err(e) => errors.push(format!("{}: {e}", p.id())),
            }
        }

        // 2. Smart cross-source fallback ("换源播放")
        let query = format!("{} {}", track.name, track.artist).trim().to_string();
        if !query.is_empty() {
            for p in self.all_providers() {
                if p.id().eq_ignore_ascii_case(&track.source) {
                    continue;
                }
                if let Ok(sr) = p.search(&query, 1, 8).await {
                    if let Some(candidate) = pick_best_match(track, &sr.tracks) {
                        match p.get_url(candidate, quality).await {
                            Ok(resolved) if !resolved.url.trim().is_empty() => {
                                let proxy_url = proxy
                                    .register(resolved.url.clone(), resolved.headers.clone())
                                    .await;
                                return Ok(StreamInfo {
                                    url: resolved.url,
                                    proxy_url,
                                    quality: resolved.quality,
                                    source: p.id().to_string(),
                                    headers: resolved.headers,
                                });
                            }
                            Ok(_) => errors.push(format!("{} fallback: empty URL", p.id())),
                            Err(e) => errors.push(format!("{} fallback: {e}", p.id())),
                        }
                    }
                }
            }

            // 3. Final safety-net fallback: iTunes preview stream
            if let Ok(resp) = self
                .client
                .get(format!(
                    "https://itunes.apple.com/search?term={}&media=music&limit=5",
                    urlencoding::encode(&query)
                ))
                .timeout(Duration::from_secs(6))
                .send()
                .await
            {
                if let Ok(json) = resp.json::<serde_json::Value>().await {
                    if let Some(preview_url) = json
                        .get("results")
                        .and_then(|v| v.as_array())
                        .and_then(|arr| arr.first())
                        .and_then(|item| item.get("previewUrl"))
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty())
                    {
                        let proxy_url = proxy.register(preview_url.to_string(), HashMap::new()).await;
                        return Ok(StreamInfo {
                            url: preview_url.to_string(),
                            proxy_url,
                            quality: "128k".to_string(),
                            source: "itunes".to_string(),
                            headers: HashMap::new(),
                        });
                    }
                }
            }
        }

        Err(format!(
            "Failed to resolve playable URL for '{}': {}",
            track.name,
            errors.join(" | ")
        ))
    }

    pub async fn get_lyric(&self, track: &Track) -> Result<LyricData, String> {
        if track.source == "local" {
            // Try finding online lyrics by name + artist for local songs
            return self.search_lyric_fallback(track).await;
        }

        if let Some(p) = self.provider(&track.source) {
            if let Ok(lyric) = p.get_lyric(track).await {
                if !lyric.lyric.trim().is_empty() {
                    return Ok(lyric);
                }
            }
        }

        self.search_lyric_fallback(track).await
    }

    async fn search_lyric_fallback(&self, track: &Track) -> Result<LyricData, String> {
        let query = format!("{} {}", track.name, track.artist).trim().to_string();
        if query.is_empty() {
            return Ok(LyricData {
                lyric: String::new(),
                tlyric: None,
                rlyric: None,
            });
        }

        for p in self.all_providers() {
            if p.id().eq_ignore_ascii_case(&track.source) {
                continue;
            }
            if let Ok(sr) = p.search(&query, 1, 5).await {
                if let Some(candidate) = pick_best_match(track, &sr.tracks) {
                    if let Ok(lyric) = p.get_lyric(candidate).await {
                        if !lyric.lyric.trim().is_empty() {
                            return Ok(lyric);
                        }
                    }
                }
            }
        }

        Ok(LyricData {
            lyric: String::new(),
            tlyric: None,
            rlyric: None,
        })
    }
}

pub fn interleave_and_dedup(lists: Vec<Vec<Track>>, limit: usize) -> Vec<Track> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let max_len = lists.iter().map(|l| l.len()).max().unwrap_or(0);

    for idx in 0..max_len {
        for list in &lists {
            if let Some(track) = list.get(idx) {
                let key = (
                    normalize_key(&track.name),
                    normalize_key(&track.artist),
                );
                if seen.insert(key) {
                    out.push(track.clone());
                    if out.len() >= limit {
                        return out;
                    }
                }
            }
        }
    }
    out
}

pub fn pick_best_match<'a>(target: &Track, candidates: &'a [Track]) -> Option<&'a Track> {
    let target_name = normalize_key(&target.name);
    let target_artist = normalize_key(&target.artist);

    candidates
        .iter()
        .max_by_key(|cand| {
            let c_name = normalize_key(&cand.name);
            let c_artist = normalize_key(&cand.artist);
            let mut score = 0i32;
            if c_name == target_name {
                score += 10;
            } else if c_name.contains(&target_name) || target_name.contains(&c_name) {
                score += 5;
            }
            if !target_artist.is_empty() && !c_artist.is_empty() {
                if c_artist == target_artist {
                    score += 8;
                } else if c_artist.contains(&target_artist) || target_artist.contains(&c_artist) {
                    score += 4;
                }
            }
            if target.duration_ms > 0 && cand.duration_ms > 0 {
                let diff = target.duration_ms.abs_diff(cand.duration_ms);
                if diff < 3_000 {
                    score += 3;
                } else if diff > 30_000 {
                    score -= 4;
                }
            }
            score
        })
        .filter(|cand| {
            let c_name = normalize_key(&cand.name);
            c_name == target_name
                || c_name.contains(&target_name)
                || target_name.contains(&c_name)
        })
}

fn normalize_key(s: &str) -> String {
    s.trim()
        .to_ascii_lowercase()
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '(' | ')' | '（' | '）' | '-' | '_'))
        .collect()
}
