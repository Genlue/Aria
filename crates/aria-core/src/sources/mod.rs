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
    #[allow(dead_code)]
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
            self.tx.clone(),
            self.kg.clone(),
            self.kw.clone(),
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

        // Aggregated search across all sources with per-provider soft timeout
        let per_source = (limit / 2).clamp(10, 30);
        let soft_timeout = Duration::from_secs(5);
        let (r_wy, r_tx, r_kg, r_kw) = tokio::join!(
            tokio::time::timeout(soft_timeout, self.wy.search(kw, page, per_source)),
            tokio::time::timeout(soft_timeout, self.tx.search(kw, page, per_source)),
            tokio::time::timeout(soft_timeout, self.kg.search(kw, page, per_source)),
            tokio::time::timeout(soft_timeout, self.kw.search(kw, page, per_source)),
        );

        let mut lists = Vec::new();
        let mut total = 0u32;
        let mut errors = Vec::new();

        for res in [r_wy, r_tx, r_kg, r_kw] {
            match res {
                Ok(Ok(sr)) => {
                    total = total.saturating_add(sr.total);
                    if !sr.tracks.is_empty() {
                        lists.push(sr.tracks);
                    }
                }
                Ok(Err(e)) => errors.push(e),
                Err(_) => errors.push("部分音源响应超时".to_string()),
            }
        }

        if lists.is_empty() && !errors.is_empty() {
            return Err(errors.join("; "));
        }

        let merged = merge_and_rank_search(kw, lists, limit as usize);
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

        let (r_wy, r_tx, r_kg, r_kw) = tokio::join!(
            self.wy.get_charts(),
            self.tx.get_charts(),
            self.kg.get_charts(),
            self.kw.get_charts(),
        );

        let mut charts = Vec::new();
        let mut errors = Vec::new();
        for res in [r_wy, r_tx, r_kg, r_kw] {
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
        let (r_wy, r_tx, r_kg, r_kw) = tokio::join!(
            self.wy.get_hot_playlists(page, per_source),
            self.tx.get_hot_playlists(page, per_source),
            self.kg.get_hot_playlists(page, per_source),
            self.kw.get_hot_playlists(page, per_source),
        );

        let mut lists = Vec::new();
        let mut errors = Vec::new();
        for res in [r_wy, r_tx, r_kg, r_kw] {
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

    /// Find strictly-verified cross-source fallback candidates for `track`,
    /// sorted from highest match score to lowest.
    /// Rejects covers by different singers, instrumentals (伴奏), DJ/Remix versions, and duration mismatches.
    pub async fn find_fallback_candidates(&self, track: &Track) -> Vec<Track> {
        let clean_name = clean_music_text(&track.name);
        let clean_artist = clean_music_text(&track.artist);
        let query = if clean_artist.is_empty() || is_unknown_artist(&clean_artist) {
            clean_name
        } else {
            format!("{clean_name} {clean_artist}")
        }
        .trim()
        .to_string();

        if query.is_empty() {
            return Vec::new();
        }

        let fallback_providers: Vec<Arc<dyn MusicProvider>> = self
            .all_providers()
            .into_iter()
            .filter(|p| !p.id().eq_ignore_ascii_case(&track.source))
            .collect();

        let search_futs = fallback_providers.into_iter().map(|p| {
            let q = query.clone();
            async move {
                let res = tokio::time::timeout(Duration::from_secs(5), p.search(&q, 1, 10)).await;
                (p, res)
            }
        });
        let search_results = futures_util::future::join_all(search_futs).await;

        let mut scored_candidates: Vec<(i32, usize, Track)> = Vec::new();
        for (_p, res) in search_results {
            if let Ok(Ok(sr)) = res {
                let ranked = rank_candidates_for_track(track, &sr.tracks);
                // Keep up to top 2 strictly verified candidates per platform
                for (rank_idx, (score, cand)) in ranked.into_iter().take(2).enumerate() {
                    scored_candidates.push((score, rank_idx, cand.clone()));
                }
            }
        }

        // Sort globally by score descending, then by original search rank ascending
        scored_candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

        scored_candidates.into_iter().map(|(_, _, t)| t).collect()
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
                cached: false,
                cache_kind: None,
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
                        cached: false,
                        cache_kind: None,
                    });
                }
                Ok(_) => errors.push(format!("{}: empty stream URL", p.id())),
                Err(e) => errors.push(format!("{}: {e}", p.id())),
            }
        }

        // 2. Strict cross-source fallback ("换源播放") — ranked by match accuracy across all platforms
        let candidates = self.find_fallback_candidates(track).await;
        if candidates.is_empty() {
            errors.push("跨源匹配未找到同歌手原版曲目".to_string());
        } else {
            let mut resolve_futs = Vec::new();
            for cand in &candidates {
                if let Some(p) = self.provider(&cand.source) {
                    let q = quality.to_string();
                    let c = cand.clone();
                    resolve_futs.push(async move {
                        let pid = p.id();
                        let res = tokio::time::timeout(Duration::from_secs(6), p.get_url(&c, &q)).await;
                        (pid, c, res)
                    });
                }
            }

            // join_all preserves the exact score-sorted order of `candidates`
            let resolved_list = futures_util::future::join_all(resolve_futs).await;
            for (pid, _cand, res) in resolved_list {
                match res {
                    Ok(Ok(resolved)) if !resolved.url.trim().is_empty() => {
                        let proxy_url = proxy
                            .register(resolved.url.clone(), resolved.headers.clone())
                            .await;
                        return Ok(StreamInfo {
                            url: resolved.url,
                            proxy_url,
                            quality: resolved.quality,
                            source: pid.to_string(),
                            headers: resolved.headers,
                            cached: false,
                            cache_kind: None,
                        });
                    }
                    Ok(Ok(_)) => errors.push(format!("{pid} fallback: empty URL")),
                    Ok(Err(e)) => errors.push(format!("{pid} fallback: {e}")),
                    Err(_) => errors.push(format!("{pid} fallback: timeout")),
                }
            }
        }

        Err(format!(
            "未能解析 '{}' ({}) 的可用音源（请导入/启用支持该平台的 LX 自定义音源）：{}",
            track.name,
            track.artist,
            errors.join(" | ")
        ))
    }

    pub async fn get_lyric(&self, track: &Track) -> Result<LyricData, String> {
        if track.source == "local" {
            return self.search_lyric_fallback(track).await;
        }

        if let Some(p) = self.provider(&track.source) {
            if let Ok(lyric) = p.get_lyric(track).await {
                if !lyric.lyric.trim().is_empty() {
                    let has_trans = lyric
                        .tlyric
                        .as_deref()
                        .is_some_and(|t| !t.trim().is_empty());
                    if !has_trans && needs_translation_enrichment(&lyric.lyric) {
                        if let Some(enriched) = self.enrich_lyric_translation(track, lyric.clone()).await {
                            return Ok(enriched);
                        }
                    }
                    return Ok(lyric);
                }
            }
        }

        self.search_lyric_fallback(track).await
    }

    async fn enrich_lyric_translation(
        &self,
        track: &Track,
        primary: LyricData,
    ) -> Option<LyricData> {
        let mut candidates = self.find_fallback_candidates(track).await;
        if candidates.is_empty() {
            return None;
        }
        // Prioritize platforms with highest translation coverage (NetEase, QQ, Kugou)
        candidates.sort_by_key(|c| match c.source.as_str() {
            "wy" => 0,
            "tx" => 1,
            "kg" => 2,
            _ => 3,
        });

        let futs = candidates.into_iter().take(4).map(|cand| {
            let p_opt = self.provider(&cand.source);
            async move {
                let p = p_opt?;
                let lyric = tokio::time::timeout(Duration::from_secs(5), p.get_lyric(&cand))
                    .await
                    .ok()?
                    .ok()?;
                let has_trans = lyric
                    .tlyric
                    .as_deref()
                    .is_some_and(|t| !t.trim().is_empty());
                if !lyric.lyric.trim().is_empty() && has_trans {
                    Some(lyric)
                } else {
                    None
                }
            }
        });

        for maybe_lyric in futures_util::future::join_all(futs).await {
            if let Some(fallback) = maybe_lyric {
                if let Some(ref tl) = fallback.tlyric {
                    if timestamps_align(&primary.lyric, tl) {
                        return Some(LyricData {
                            lyric: primary.lyric,
                            tlyric: Some(tl.clone()),
                            rlyric: primary.rlyric.or(fallback.rlyric),
                        });
                    }
                }
                return Some(fallback);
            }
        }
        None
    }

    async fn search_lyric_fallback(&self, track: &Track) -> Result<LyricData, String> {
        let mut candidates = self.find_fallback_candidates(track).await;
        if candidates.is_empty() {
            return Ok(LyricData {
                lyric: String::new(),
                tlyric: None,
                rlyric: None,
            });
        }
        candidates.sort_by_key(|c| match c.source.as_str() {
            "wy" => 0,
            "tx" => 1,
            "kg" => 2,
            _ => 3,
        });

        let futs = candidates.into_iter().take(4).map(|cand| {
            let p_opt = self.provider(&cand.source);
            async move {
                let p = p_opt?;
                let lyric = tokio::time::timeout(Duration::from_secs(5), p.get_lyric(&cand))
                    .await
                    .ok()?
                    .ok()?;
                if !lyric.lyric.trim().is_empty() {
                    Some(lyric)
                } else {
                    None
                }
            }
        });

        let results: Vec<LyricData> = futures_util::future::join_all(futs)
            .await
            .into_iter()
            .flatten()
            .collect();

        if let Some(with_trans) = results.iter().find(|l| {
            l.tlyric
                .as_deref()
                .is_some_and(|t| !t.trim().is_empty())
        }) {
            return Ok(with_trans.clone());
        }

        if let Some(first) = results.into_iter().next() {
            return Ok(first);
        }

        Ok(LyricData {
            lyric: String::new(),
            tlyric: None,
            rlyric: None,
        })
    }
}

fn extract_lrc_timestamps_ms(raw: &str) -> Vec<u64> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let mut rest = line.trim();
        while rest.starts_with('[') {
            if let Some(end) = rest.find(']') {
                let tag = &rest[1..end];
                if let Some((m, s)) = tag.split_once(':') {
                    if let (Ok(mins), Ok(secs)) = (
                        m.trim().parse::<u64>(),
                        s.trim().replace(':', ".").parse::<f64>(),
                    ) {
                        out.push(mins * 60_000 + (secs * 1000.0).round() as u64);
                        rest = rest[end + 1..].trim_start();
                        continue;
                    }
                }
            }
            break;
        }
    }
    out
}

fn timestamps_align(primary_lrc: &str, tlyric: &str) -> bool {
    let p_ts = extract_lrc_timestamps_ms(primary_lrc);
    let t_ts = extract_lrc_timestamps_ms(tlyric);
    if p_ts.is_empty() || t_ts.is_empty() {
        return false;
    }
    let matched = t_ts
        .iter()
        .filter(|&&tt| p_ts.iter().any(|&pt| pt.abs_diff(tt) <= 800))
        .count();
    matched * 10 >= t_ts.len() * 3
}

fn needs_translation_enrichment(lrc: &str) -> bool {
    let mut hanzi = 0usize;
    let mut kana_or_hangul = 0usize;
    let mut latin = 0usize;
    for raw in lrc.lines() {
        let mut rest = raw.trim();
        let mut had_ts = false;
        while rest.starts_with('[') {
            if let Some(end) = rest.find(']') {
                let tag = &rest[1..end];
                if tag.split_once(':').is_some_and(|(m, _)| m.trim().chars().all(|c| c.is_ascii_digit())) {
                    had_ts = true;
                    rest = rest[end + 1..].trim_start();
                    continue;
                }
            }
            break;
        }
        if !had_ts || rest.is_empty() {
            continue;
        }
        if rest.starts_with("作词")
            || rest.starts_with("作曲")
            || rest.starts_with("编曲")
            || rest.starts_with("制作人")
        {
            continue;
        }
        for ch in rest.chars() {
            if ('\u{3040}'..='\u{30FF}').contains(&ch) || ('\u{AC00}'..='\u{D7AF}').contains(&ch) {
                kana_or_hangul += 1;
            } else if ('\u{4E00}'..='\u{9FFF}').contains(&ch) {
                hanzi += 1;
            } else if ch.is_ascii_alphabetic() {
                latin += 1;
            }
        }
    }
    if kana_or_hangul >= 4 {
        return true;
    }
    let total = hanzi + latin;
    total >= 16 && latin * 10 >= total * 4
}

/* ---- HTML Entity & Highlight Tag Cleaner ---- */

pub fn clean_music_text(raw: &str) -> String {
    if raw.is_empty() {
        return String::new();
    }
    let mut s = raw
        .replace("<em>", "")
        .replace("</em>", "")
        .replace("<font>", "")
        .replace("</font>", "")
        .replace("&nbsp;", " ")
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
        .replace("&#38;", "&");

    if s.contains("  ") {
        s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    }
    s.trim().to_string()
}

/* ---- Aggregated Search Merging & Relevance Ranking ---- */

#[allow(dead_code)]
pub fn interleave_and_dedup(lists: Vec<Vec<Track>>, limit: usize) -> Vec<Track> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let max_len = lists.iter().map(|l| l.len()).max().unwrap_or(0);

    for idx in 0..max_len {
        for list in &lists {
            if let Some(track) = list.get(idx) {
                let key = (
                    track.source.to_ascii_lowercase(),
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

/// Merge multi-platform search results while ranking authentic matches to `keyword` above
/// cover songs (e.g. "晴天 (原唱 周杰伦) - RyaVocal") and preserving platform diversity.
pub fn merge_and_rank_search(keyword: &str, lists: Vec<Vec<Track>>, limit: usize) -> Vec<Track> {
    let kw_clean = clean_music_text(keyword);
    let kw_tokens: Vec<String> = kw_clean
        .split_whitespace()
        .map(normalize_key)
        .filter(|s| !s.is_empty())
        .collect();
    let kw_full = normalize_key(&kw_clean);

    let mut seen = HashSet::new();
    let mut candidates: Vec<(i32, usize, usize, Track)> = Vec::new();
    let max_len = lists.iter().map(|l| l.len()).max().unwrap_or(0);

    for row_idx in 0..max_len {
        for (src_idx, list) in lists.iter().enumerate() {
            if let Some(track) = list.get(row_idx) {
                // Deduplicate identical (source, title, artist, album) entries within the same platform
                let dedup_key = (
                    track.source.to_ascii_lowercase(),
                    normalize_key(&track.name),
                    normalize_key(&track.artist),
                    normalize_key(&track.album),
                );
                if !seen.insert(dedup_key) {
                    continue;
                }
                let rel_tier = score_search_relevance(track, &kw_full, &kw_tokens);
                candidates.push((rel_tier, row_idx, src_idx, track.clone()));
            }
        }
    }

    // Sort by relevance tier descending, then by search row index, then by platform order
    candidates.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| a.1.cmp(&b.1))
            .then_with(|| a.2.cmp(&b.2))
    });

    candidates
        .into_iter()
        .take(limit)
        .map(|(_, _, _, t)| t)
        .collect()
}

fn score_search_relevance(track: &Track, kw_full: &str, kw_tokens: &[String]) -> i32 {
    if kw_full.is_empty() {
        return 0;
    }
    let name_norm = normalize_key(&track.name);
    let base_name = normalize_key(&strip_bracket_suffixes(&track.name));
    let artist_norm = normalize_key(&track.artist);
    let flags = detect_version_flags(&track.name, &track.album);

    let mut score = 0i32;

    if kw_tokens.len() >= 2 {
        // Multi-word query like "晴天 周杰伦" or "周杰伦 晴天"
        let mut name_hit = false;
        let mut artist_hit = false;
        for tok in kw_tokens {
            if base_name == *tok || name_norm == *tok {
                name_hit = true;
                score += 15;
            } else if base_name.contains(tok) {
                name_hit = true;
                score += 8;
            }
            if artist_norm == *tok || artist_norm.contains(tok) {
                artist_hit = true;
                score += 15;
            }
        }
        if name_hit && artist_hit {
            score += 25;
        } else if !artist_hit {
            // Query specified an artist (or second term) that is NOT in track.artist!
            // If the term appears inside track.name as "(原唱 周杰伦)", heavily penalize cover!
            score -= 20;
        }
    } else {
        // Single-token query like "晴天" or "周杰伦"
        if base_name == kw_full || name_norm == kw_full {
            score += 25;
        } else if artist_norm == kw_full {
            score += 22;
        } else if base_name.contains(kw_full) || artist_norm.contains(kw_full) {
            score += 10;
        }
    }

    // Penalize unsolicited covers, instrumentals, DJ remixes unless the user searched for them
    let kw_flags = detect_version_flags(kw_full, "");
    if flags.is_cover && !kw_flags.is_cover {
        score -= 30;
    }
    if flags.is_instrumental && !kw_flags.is_instrumental {
        score -= 25;
    }
    if flags.is_remix && !kw_flags.is_remix {
        score -= 20;
    }
    if flags.is_live && !kw_flags.is_live {
        score -= 8;
    }

    // Quantize into relevance tiers (buckets of 10) so platforms still interleave naturally within the same tier
    score / 10
}

/* ---- Strict Cross-Source Song Matching Engine ---- */

const MIN_MATCH_SCORE: i32 = 35;

#[derive(Debug, Clone, Copy, Default)]
struct VersionFlags {
    is_live: bool,
    is_instrumental: bool,
    is_cover: bool,
    is_remix: bool,
    is_snippet_or_medley: bool,
}

fn detect_version_flags(name: &str, album: &str) -> VersionFlags {
    let n = name.to_lowercase();
    let a = album.to_lowercase();

    let is_instrumental = [
        "伴奏",
        "纯音乐",
        "卡拉ok",
        "karaoke",
        "ktv",
        "instrumental",
        "inst.",
        "off vocal",
        "offvocal",
        "消音",
        "无人声",
    ]
    .iter()
    .any(|kw| n.contains(kw));

    let is_cover = [
        "翻唱",
        "原唱",
        "cover",
        "女声版",
        "男声版",
        "童声版",
        "钢琴版",
        "吉他版",
        "古筝版",
        "二胡版",
        "笛子版",
        "小提琴版",
        "萨克斯",
        "八音盒",
        "尤克里里",
    ]
    .iter()
    .any(|kw| n.contains(kw));

    let is_remix = [
        "dj",
        "remix",
        "bootleg",
        "mashup",
        "慢摇",
        "加速",
        "倍速",
        "降调",
        "升调",
        "0.8x",
        "0.9x",
        "1.1x",
        "1.2x",
        "1.3x",
        "sped up",
        "slowed",
    ]
    .iter()
    .any(|kw| n.contains(kw));

    let is_snippet_or_medley = [
        "片段",
        "铃声",
        "串烧",
        "medley",
        "试听版",
    ]
    .iter()
    .any(|kw| n.contains(kw))
        || n.contains('+');

    let is_live = ["live", "现场", "演唱会", "音乐节", "音乐会", "巡演"]
        .iter()
        .any(|kw| n.contains(kw) || a.contains(kw));

    VersionFlags {
        is_live,
        is_instrumental,
        is_cover,
        is_remix,
        is_snippet_or_medley,
    }
}

/// Rank all valid candidates for `target` in descending score order, preserving earlier
/// search index on ties (avoiding Rust `max_by_key`'s last-element tie-breaking trap).
pub fn rank_candidates_for_track<'a>(
    target: &Track,
    candidates: &'a [Track],
) -> Vec<(i32, &'a Track)> {
    let mut ranked: Vec<(i32, usize, &'a Track)> = candidates
        .iter()
        .enumerate()
        .filter_map(|(idx, cand)| {
            let score = match_track_score(target, cand)?;
            if score >= MIN_MATCH_SCORE {
                Some((score, idx, cand))
            } else {
                None
            }
        })
        .collect();

    // Sort by score descending, then by search relevance index ascending!
    ranked.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    ranked.into_iter().map(|(s, _, c)| (s, c)).collect()
}

#[allow(dead_code)]
pub fn pick_best_match<'a>(target: &Track, candidates: &'a [Track]) -> Option<&'a Track> {
    rank_candidates_for_track(target, candidates)
        .into_iter()
        .next()
        .map(|(_, cand)| cand)
}

pub fn match_track_score(target: &Track, cand: &Track) -> Option<i32> {
    let t_clean_name = clean_music_text(&target.name);
    let c_clean_name = clean_music_text(&cand.name);
    let t_full = normalize_key(&t_clean_name);
    let c_full = normalize_key(&c_clean_name);

    if t_full.is_empty() || c_full.is_empty() {
        return None;
    }

    let t_flags = detect_version_flags(&t_clean_name, &target.album);
    let c_flags = detect_version_flags(&c_clean_name, &cand.album);

    // 1. Hard version exclusion rules: never match instrumental, cover, DJ/remix, or medley
    //    unless the target track itself is also that version type!
    if !t_flags.is_instrumental && c_flags.is_instrumental {
        return None;
    }
    if !t_flags.is_cover && c_flags.is_cover {
        return None;
    }
    if !t_flags.is_remix && c_flags.is_remix {
        return None;
    }
    if !t_flags.is_snippet_or_medley && c_flags.is_snippet_or_medley {
        return None;
    }

    // 2. Title matching
    let t_base = {
        let stripped = normalize_key(&strip_bracket_suffixes(&t_clean_name));
        if stripped.is_empty() {
            t_full.clone()
        } else {
            stripped
        }
    };
    let c_base = {
        let stripped = normalize_key(&strip_bracket_suffixes(&c_clean_name));
        if stripped.is_empty() {
            c_full.clone()
        } else {
            stripped
        }
    };

    let mut score = 0i32;
    if c_full == t_full {
        score += 30;
    } else if c_base == t_base {
        score += 24;
    } else {
        let t_len = t_base.chars().count();
        let c_len = c_base.chars().count();
        let min_len = t_len.min(c_len);
        let max_len = t_len.max(c_len);
        // Only allow substring title match when both titles are >= 2 chars and length ratio >= 60%
        if min_len >= 2 && (min_len * 100 / max_len.max(1)) >= 60 && (c_base.contains(&t_base) || t_base.contains(&c_base)) {
            score += 14;
        } else {
            return None;
        }
    }

    // 3. Strict Artist matching
    let t_artist_clean = clean_music_text(&target.artist);
    let c_artist_clean = clean_music_text(&cand.artist);
    let t_has_artist = !t_artist_clean.is_empty() && !is_unknown_artist(&t_artist_clean);
    let c_has_artist = !c_artist_clean.is_empty() && !is_unknown_artist(&c_artist_clean);

    if t_has_artist {
        if !c_has_artist {
            return None;
        }
        let artist_pts = score_artist_match(&t_artist_clean, &c_artist_clean);
        if artist_pts <= 0 {
            // Completely different singer (e.g. cover singer on NetEase): hard reject!
            return None;
        }
        score += artist_pts;
    }

    // 4. Duration validation
    if target.duration_ms > 0 && cand.duration_ms > 0 {
        let diff = target.duration_ms.abs_diff(cand.duration_ms);
        if diff > 45_000 {
            // More than 45s difference -> different version, snippet, or medley
            return None;
        }
        if !t_flags.is_live && c_flags.is_live && diff > 15_000 {
            return None;
        }
        if diff <= 2_000 {
            score += 10;
        } else if diff <= 5_000 {
            score += 6;
        } else if diff <= 12_000 {
            score += 2;
        } else if diff <= 25_000 {
            score -= 5;
        } else {
            score -= 12;
        }
    }

    // 5. Studio vs Live alignment
    if t_flags.is_live == c_flags.is_live {
        score += 6;
    } else if !t_flags.is_live && c_flags.is_live {
        score -= 14;
    } else {
        score -= 8;
    }

    // 6. Album match bonus
    let t_alb = normalize_key(&clean_music_text(&target.album));
    let c_alb = normalize_key(&clean_music_text(&cand.album));
    if !t_alb.is_empty() && !c_alb.is_empty() && t_alb != "localmusic" {
        if t_alb == c_alb {
            score += 6;
        } else if t_alb.contains(&c_alb) || c_alb.contains(&t_alb) {
            score += 3;
        }
    }

    Some(score)
}

fn is_unknown_artist(artist: &str) -> bool {
    let norm = normalize_key(artist);
    norm.is_empty()
        || norm == "unknownartist"
        || norm == "unknown"
        || norm == "未知歌手"
        || norm == "未知"
        || norm == "群星"
        || norm == "variousartists"
}

fn score_artist_match(target_artist: &str, cand_artist: &str) -> i32 {
    let t_norm = normalize_key(target_artist);
    let c_norm = normalize_key(cand_artist);
    if t_norm.is_empty() || c_norm.is_empty() {
        return 0;
    }
    if t_norm == c_norm {
        return 25;
    }

    let t_tokens = extract_artist_tokens(target_artist);
    let c_tokens = extract_artist_tokens(cand_artist);
    if t_tokens.is_empty() || c_tokens.is_empty() {
        return 0;
    }

    let mut matched_count = 0usize;
    for t_tok in &t_tokens {
        let hit = c_tokens.iter().any(|c_tok| {
            if t_tok == c_tok {
                return true;
            }
            let min_chars = t_tok.chars().count().min(c_tok.chars().count());
            min_chars >= 2 && (t_tok.contains(c_tok) || c_tok.contains(t_tok))
        });
        if hit {
            matched_count += 1;
        }
    }

    if matched_count == 0 {
        0
    } else if matched_count >= t_tokens.len() && matched_count >= c_tokens.len() {
        24
    } else if matched_count >= t_tokens.len() {
        20
    } else {
        15
    }
}

fn extract_artist_tokens(artist: &str) -> Vec<String> {
    let mut raw_parts = Vec::new();
    // Split on common multi-artist delimiters and brackets
    for part in artist.split(|c: char| {
        matches!(
            c,
            '/' | '&' | '、' | ',' | '，' | ';' | '；' | '|' | '(' | ')' | '（' | '）' | '[' | ']'
        )
    }) {
        let trimmed = part.trim();
        if !trimmed.is_empty() {
            raw_parts.push(trimmed.to_string());
            // If an artist combines ASCII prefix + CJK name (e.g. "G.E.M.邓紫棋"), also extract the CJK part ("邓紫棋")
            let cjk_only: String = trimmed
                .chars()
                .filter(|c| (*c as u32) > 0x2E80)
                .collect();
            if cjk_only.chars().count() >= 2 && cjk_only.len() < trimmed.len() {
                raw_parts.push(cjk_only);
            }
        }
    }

    let mut out = Vec::new();
    for p in raw_parts {
        let n = normalize_key(&p);
        if !n.is_empty() && !matches!(n.as_str(), "feat" | "ft" | "with" | "vs") && !out.contains(&n)
        {
            out.push(n);
        }
    }
    out
}

fn strip_bracket_suffixes(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut depth = 0i32;
    for c in s.chars() {
        match c {
            '(' | '（' | '[' | '【' => {
                depth += 1;
            }
            ')' | '）' | ']' | '】' => {
                if depth > 0 {
                    depth -= 1;
                }
            }
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out.trim().to_string()
}

pub fn normalize_key(s: &str) -> String {
    s.trim()
        .chars()
        .flat_map(|c| c.to_lowercase())
        .filter(|c| {
            !c.is_whitespace()
                && !matches!(
                    c,
                    '('
                        | ')'
                        | '（'
                        | '）'
                        | '['
                        | ']'
                        | '【'
                        | '】'
                        | '《'
                        | '》'
                        | '-'
                        | '_'
                        | '/'
                        | '&'
                        | '、'
                        | ','
                        | '，'
                        | '.'
                        | '·'
                        | ':'
                        | '：'
                        | '\''
                        | '"'
                        | '“'
                        | '”'
                        | '’'
                        | '‘'
                )
        })
        .collect()
}
