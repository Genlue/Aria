use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt;
use tokio::sync::Semaphore;

use crate::models::{
    CacheStats, CachedAudioEntry, ChartInfo, LyricData, PlaylistDetail, PlaylistSummary,
    SearchResult, Track,
};
use crate::storage::now_epoch_secs;

const MIN_REMOTE_AUDIO_BYTES: u64 = 4096;
const MAX_SEARCH_CACHE_ENTRIES: usize = 100;
const MAX_LIST_CACHE_ENTRIES: usize = 80;

const CHARTS_TTL: Duration = Duration::from_secs(15 * 60);
const PLAYLISTS_TTL: Duration = Duration::from_secs(10 * 60);
const TRACKS_TTL: Duration = Duration::from_secs(10 * 60);
const SEARCH_TTL: Duration = Duration::from_secs(5 * 60);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CachedLyricEntry {
    lyric_key: String,
    track_key: String,
    file_name: String,
    size_bytes: u64,
    created_at: u64,
    last_accessed_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct CacheIndex {
    #[serde(default)]
    audio: HashMap<String, CachedAudioEntry>,
    #[serde(default)]
    lyrics: HashMap<String, CachedLyricEntry>,
}

#[derive(Default)]
struct ApiMemoryCache {
    charts: HashMap<String, (Instant, Vec<ChartInfo>)>,
    hot_playlists: HashMap<String, (Instant, Vec<PlaylistSummary>)>,
    chart_tracks: HashMap<String, (Instant, SearchResult)>,
    playlist_tracks: HashMap<String, (Instant, PlaylistDetail)>,
    search: HashMap<String, (Instant, SearchResult)>,
}

impl ApiMemoryCache {
    fn entry_count(&self) -> usize {
        let now = Instant::now();
        self.charts
            .values()
            .filter(|(t, _)| now.duration_since(*t) < CHARTS_TTL)
            .count()
            + self
                .hot_playlists
                .values()
                .filter(|(t, _)| now.duration_since(*t) < PLAYLISTS_TTL)
                .count()
            + self
                .chart_tracks
                .values()
                .filter(|(t, _)| now.duration_since(*t) < TRACKS_TTL)
                .count()
            + self
                .playlist_tracks
                .values()
                .filter(|(t, _)| now.duration_since(*t) < TRACKS_TTL)
                .count()
            + self
                .search
                .values()
                .filter(|(t, _)| now.duration_since(*t) < SEARCH_TTL)
                .count()
    }

    fn clear(&mut self) {
        self.charts.clear();
        self.hot_playlists.clear();
        self.chart_tracks.clear();
        self.playlist_tracks.clear();
        self.search.clear();
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct LibraryDownloadIndex {
    #[serde(default)]
    tracks: HashMap<String, CachedAudioEntry>,
}

#[derive(Clone, Debug)]
struct CachePaths {
    cache_dir: PathBuf,
    audio_dir: PathBuf,
    lyrics_dir: PathBuf,
    index_path: PathBuf,
    library_download_dir: PathBuf,
    library_index_path: PathBuf,
}

impl CachePaths {
    fn new(cache_dir: &Path, library_download_dir: &Path) -> Self {
        let cache_dir = cache_dir.to_path_buf();
        let library_download_dir = library_download_dir.to_path_buf();
        Self {
            audio_dir: cache_dir.join("audio"),
            lyrics_dir: cache_dir.join("lyrics"),
            index_path: cache_dir.join("index.json"),
            library_index_path: library_download_dir.join("index.json"),
            cache_dir,
            library_download_dir,
        }
    }
}

#[derive(Clone)]
pub struct CacheManager {
    paths: Arc<RwLock<CachePaths>>,
    /// Default (app data) roots — used by "restore default location".
    default_roots: Arc<(PathBuf, PathBuf)>,
    index: Arc<RwLock<CacheIndex>>,
    library_index: Arc<RwLock<LibraryDownloadIndex>>,
    in_flight: Arc<Mutex<HashSet<String>>>,
    library_in_flight: Arc<Mutex<HashSet<String>>>,
    protected_track_key: Arc<RwLock<Option<String>>>,
    protected_library_keys: Arc<RwLock<HashSet<String>>>,
    download_sem: Arc<Semaphore>,
    client: reqwest::Client,
    api_cache: Arc<RwLock<ApiMemoryCache>>,
}

impl CacheManager {
    pub fn new(base_dir: &Path) -> Result<Self, String> {
        Self::new_with_dirs(&base_dir.join("cache"), &base_dir.join("library_cache"))
    }

    pub fn new_with_dirs(cache_dir: &Path, library_download_dir: &Path) -> Result<Self, String> {
        let paths = CachePaths::new(cache_dir, library_download_dir);
        fs::create_dir_all(&paths.audio_dir)
            .map_err(|e| format!("Failed to create audio cache dir: {e}"))?;
        fs::create_dir_all(&paths.lyrics_dir)
            .map_err(|e| format!("Failed to create lyrics cache dir: {e}"))?;
        fs::create_dir_all(&paths.library_download_dir)
            .map_err(|e| format!("Failed to create library download cache dir: {e}"))?;

        cleanup_orphan_part_files(&paths.audio_dir);
        cleanup_orphan_part_files(&paths.library_download_dir);

        let mut index: CacheIndex = read_index(&paths.index_path);
        let pruned = prune_missing_files(&mut index, &paths.audio_dir, &paths.lyrics_dir);

        let mut library_index: LibraryDownloadIndex = read_library_index(&paths.library_index_path);
        let lib_pruned = prune_missing_library_files(&mut library_index, &paths.library_download_dir);

        let client = crate::http_utils::build_direct_client(
            Duration::from_secs(5),
            Some(Duration::from_secs(180)),
        )
        .map_err(|e| format!("Failed to build cache HTTP client: {e}"))?;

        let mgr = Self {
            default_roots: Arc::new((paths.cache_dir.clone(), paths.library_download_dir.clone())),
            paths: Arc::new(RwLock::new(paths)),
            index: Arc::new(RwLock::new(index)),
            library_index: Arc::new(RwLock::new(library_index)),
            in_flight: Arc::new(Mutex::new(HashSet::new())),
            library_in_flight: Arc::new(Mutex::new(HashSet::new())),
            protected_track_key: Arc::new(RwLock::new(None)),
            protected_library_keys: Arc::new(RwLock::new(HashSet::new())),
            download_sem: Arc::new(Semaphore::new(2)),
            client,
            api_cache: Arc::new(RwLock::new(ApiMemoryCache::default())),
        };

        if pruned {
            let _ = mgr.persist_index();
        }
        if lib_pruned {
            let _ = mgr.persist_library_index();
        }

        Ok(mgr)
    }

    fn snapshot(&self) -> CachePaths {
        self.paths
            .read()
            .map(|guard| guard.clone())
            .unwrap_or_else(|poisoned| poisoned.into_inner().clone())
    }

    fn audio_dir(&self) -> PathBuf {
        self.snapshot().audio_dir
    }

    fn lyrics_dir(&self) -> PathBuf {
        self.snapshot().lyrics_dir
    }

    fn index_path(&self) -> PathBuf {
        self.snapshot().index_path
    }

    fn library_index_path(&self) -> PathBuf {
        self.snapshot().library_index_path
    }

    pub fn cache_dir(&self) -> PathBuf {
        self.snapshot().cache_dir
    }

    pub fn library_download_dir(&self) -> PathBuf {
        self.snapshot().library_download_dir
    }

    /// Default cache roots (app data dir layout) this manager was created with.
    pub fn default_cache_roots(&self) -> (PathBuf, PathBuf) {
        (
            self.default_roots.0.clone(),
            self.default_roots.1.clone(),
        )
    }

    /// Move all cached audio/lyrics/library files to `base_root` (which hosts the
    /// `cache/` and `library_cache/` folders) and repoint this manager at the new
    /// layout. Files that cannot be moved (locked / cross-device failures) are
    /// skipped and reported through the second tuple element.
    pub fn relocate_to_base(&self, base_root: &Path) -> Result<(usize, usize), String> {
        self.relocate_roots(
            &base_root.join("cache"),
            &base_root.join("library_cache"),
        )
    }

    pub fn relocate_roots(
        &self,
        new_cache_dir: &Path,
        new_library_dir: &Path,
    ) -> Result<(usize, usize), String> {
        let current = self.snapshot();
        let target = CachePaths::new(new_cache_dir, new_library_dir);
        if target.cache_dir == current.cache_dir
            && target.library_download_dir == current.library_download_dir
        {
            return Ok((0, 0));
        }

        fs::create_dir_all(&target.audio_dir)
            .map_err(|e| format!("无法创建缓存目录 {}: {e}", target.audio_dir.display()))?;
        fs::create_dir_all(&target.lyrics_dir)
            .map_err(|e| format!("无法创建缓歌词目录 {}: {e}", target.lyrics_dir.display()))?;
        fs::create_dir_all(&target.library_download_dir).map_err(|e| {
            format!(
                "无法创建曲库缓存目录 {}: {e}",
                target.library_download_dir.display()
            )
        })?;

        let mut moved = 0usize;
        let mut failed = 0usize;
        for (src, dst) in [
            (&current.audio_dir, &target.audio_dir),
            (&current.lyrics_dir, &target.lyrics_dir),
            (&current.library_download_dir, &target.library_download_dir),
        ] {
            let (m, f) = move_dir_contents(src, dst);
            moved += m;
            failed += f;
        }
        // Index files move last so an interrupted migration still keeps metadata
        // next to the files that were not moved yet.
        for (src, dst) in [
            (&current.index_path, &target.index_path),
            (&current.library_index_path, &target.library_index_path),
        ] {
            if src.exists() && !dst.exists() {
                match move_file(src, dst) {
                    Ok(()) => moved += 1,
                    Err(_) => failed += 1,
                }
            }
        }

        {
            let mut guard = self.paths.write().map_err(|e| e.to_string())?;
            *guard = target.clone();
        }
        // Files that could not follow us (locked by the player / cross-device failure)
        // must not leave dangling index entries behind.
        {
            let new_audio = target.audio_dir.clone();
            let new_lyrics = target.lyrics_dir.clone();
            let new_library = target.library_download_dir.clone();
            if let Ok(mut guard) = self.index.write() {
                prune_missing_files(&mut guard, &new_audio, &new_lyrics);
            }
            if let Ok(mut guard) = self.library_index.write() {
                prune_missing_library_files(&mut guard, &new_library);
            }
        }
        // Re-materialise both indexes at the new location (they are path-relative,
        // so the entries stay valid once the files have been moved).
        let _ = self.persist_index();
        let _ = self.persist_library_index();

        // Remove the now-empty legacy folders; `remove_dir` is a no-op when they
        // still contain leftovers (e.g. files that failed to move).
        let _ = fs::remove_dir(&current.audio_dir);
        let _ = fs::remove_dir(&current.lyrics_dir);
        let _ = fs::remove_dir(&current.library_download_dir);
        let _ = fs::remove_dir(&current.cache_dir);

        Ok((moved, failed))
    }

    pub fn is_library_track(&self, track: &Track) -> bool {
        if track.source.eq_ignore_ascii_case("local") {
            return false;
        }
        let key = make_track_key(track);
        self.protected_library_keys
            .read()
            .map(|g| g.contains(&key))
            .unwrap_or(false)
    }

    pub fn set_protected_track(&self, track_key: Option<String>) {
        if let Ok(mut guard) = self.protected_track_key.write() {
            *guard = track_key;
        }
    }

    pub fn set_protected_library_keys(&self, keys: HashSet<String>) {
        if let Ok(mut guard) = self.protected_library_keys.write() {
            *guard = keys;
        }
    }

    pub fn lookup_audio(
        &self,
        track: &Track,
        requested_quality: &str,
    ) -> Option<(PathBuf, CachedAudioEntry)> {
        if track.source.eq_ignore_ascii_case("local") {
            return None;
        }
        let t_key = make_track_key(track);
        let exact_key = make_audio_cache_key(&track.source, &track.id, requested_quality);
        let wanted_rank = quality_rank(requested_quality);

        let mut stale_keys = Vec::new();
        let chosen_key: Option<String> = {
            let guard = self.index.read().ok()?;
            if let Some(entry) = guard.audio.get(&exact_key) {
                let path = self.audio_dir().join(&entry.file_name);
                if is_valid_file(&path) {
                    Some(exact_key.clone())
                } else {
                    stale_keys.push(exact_key.clone());
                    None
                }
            } else {
                // Fallback to any cached entry for the same track with >= requested quality
                let mut best: Option<(&String, u8, u64)> = None;
                for (k, entry) in &guard.audio {
                    if entry.track_key != t_key {
                        continue;
                    }
                    let path = self.audio_dir().join(&entry.file_name);
                    if !is_valid_file(&path) {
                        stale_keys.push(k.clone());
                        continue;
                    }
                    let rank = quality_rank(&entry.actual_quality)
                        .max(quality_rank(&entry.requested_quality));
                    if rank >= wanted_rank {
                        let replace = match best {
                            None => true,
                            Some((_, best_rank, best_ts)) => {
                                rank > best_rank
                                    || (rank == best_rank && entry.last_accessed_at > best_ts)
                            }
                        };
                        if replace {
                            best = Some((k, rank, entry.last_accessed_at));
                        }
                    }
                }
                best.map(|(k, _, _)| k.clone())
            }
        };

        if !stale_keys.is_empty() {
            if let Ok(mut guard) = self.index.write() {
                for k in stale_keys {
                    guard.audio.remove(&k);
                }
            }
            let _ = self.persist_index();
        }

        let key = chosen_key?;
        let updated_entry = {
            let mut guard = self.index.write().ok()?;
            let entry = guard.audio.get_mut(&key)?;
            entry.last_accessed_at = now_epoch_secs();
            entry.play_count = entry.play_count.saturating_add(1);
            entry.clone()
        };
        let _ = self.persist_index();

        let path = self.audio_dir().join(&updated_entry.file_name);
        if is_valid_file(&path) {
            Some((path, updated_entry))
        } else {
            None
        }
    }

    pub fn has_audio_cached(&self, track: &Track, requested_quality: &str) -> bool {
        if track.source.eq_ignore_ascii_case("local") {
            return false;
        }
        let t_key = make_track_key(track);
        let exact_key = make_audio_cache_key(&track.source, &track.id, requested_quality);
        let wanted_rank = quality_rank(requested_quality);
        let Ok(guard) = self.index.read() else {
            return false;
        };
        if let Some(entry) = guard.audio.get(&exact_key) {
            return is_valid_file(&self.audio_dir().join(&entry.file_name));
        }
        guard.audio.values().any(|entry| {
            entry.track_key == t_key
                && quality_rank(&entry.actual_quality).max(quality_rank(&entry.requested_quality))
                    >= wanted_rank
                && is_valid_file(&self.audio_dir().join(&entry.file_name))
        })
    }

    pub fn cached_track_keys(&self) -> Vec<String> {
        let mut keys: HashSet<String> = HashSet::new();
        if let Ok(guard) = self.index.read() {
            for entry in guard.audio.values() {
                if is_valid_file(&self.audio_dir().join(&entry.file_name)) {
                    keys.insert(entry.track_key.clone());
                }
            }
        }
        if let Ok(guard) = self.library_index.read() {
            for entry in guard.tracks.values() {
                if is_valid_file(&self.library_download_dir().join(&entry.file_name)) {
                    keys.insert(entry.track_key.clone());
                }
            }
        }
        keys.into_iter().collect()
    }

    pub fn library_cached_track_keys(&self) -> Vec<String> {
        let Ok(guard) = self.library_index.read() else {
            return Vec::new();
        };
        guard
            .tracks
            .values()
            .filter(|entry| is_valid_file(&self.library_download_dir().join(&entry.file_name)))
            .map(|entry| entry.track_key.clone())
            .collect()
    }

    /* ---- Independent Library Download Cache (Favorites & Playlists, Unlimited, Song Files) ---- */

    pub fn lookup_library_audio(&self, track: &Track) -> Option<(PathBuf, CachedAudioEntry)> {
        if track.source.eq_ignore_ascii_case("local") {
            return None;
        }
        let t_key = make_track_key(track);
        let stale = {
            let guard = self.library_index.read().ok()?;
            match guard.tracks.get(&t_key) {
                Some(entry) => {
                    let path = self.library_download_dir().join(&entry.file_name);
                    !is_valid_file(&path)
                }
                None => return None,
            }
        };

        if stale {
            if let Ok(mut guard) = self.library_index.write() {
                guard.tracks.remove(&t_key);
            }
            let _ = self.persist_library_index();
            return None;
        }

        let updated_entry = {
            let mut guard = self.library_index.write().ok()?;
            let entry = guard.tracks.get_mut(&t_key)?;
            entry.last_accessed_at = now_epoch_secs();
            entry.play_count = entry.play_count.saturating_add(1);
            entry.clone()
        };
        let _ = self.persist_library_index();

        let path = self.library_download_dir().join(&updated_entry.file_name);
        if is_valid_file(&path) {
            Some((path, updated_entry))
        } else {
            None
        }
    }

    pub fn has_library_audio(&self, track: &Track) -> bool {
        if track.source.eq_ignore_ascii_case("local") {
            return false;
        }
        let t_key = make_track_key(track);
        let Ok(guard) = self.library_index.read() else {
            return false;
        };
        guard
            .tracks
            .get(&t_key)
            .is_some_and(|e| is_valid_file(&self.library_download_dir().join(&e.file_name)))
    }

    /// Instant-promote an already-cached regular audio file into the independent library download cache
    /// as a human-readable song file (zero network requests).
    pub fn promote_from_regular_cache(&self, track: &Track) -> Option<CachedAudioEntry> {
        if track.source.eq_ignore_ascii_case("local") {
            return None;
        }
        let t_key = make_track_key(track);
        if let Some((_, existing)) = self.lookup_library_audio(track) {
            return Some(existing);
        }

        // Find highest-quality valid regular cache entry for this track
        let best_regular = {
            let guard = self.index.read().ok()?;
            let mut best: Option<(CachedAudioEntry, u8)> = None;
            for entry in guard.audio.values() {
                if entry.track_key != t_key {
                    continue;
                }
                let src_path = self.audio_dir().join(&entry.file_name);
                if !is_valid_file(&src_path) {
                    continue;
                }
                let rank = quality_rank(&entry.actual_quality)
                    .max(quality_rank(&entry.requested_quality));
                if best.as_ref().is_none_or(|(_, r)| rank > *r) {
                    best = Some((entry.clone(), rank));
                }
            }
            best.map(|(e, _)| e)
        }?;

        let src_path = self.audio_dir().join(&best_regular.file_name);
        let ext = src_path
            .extension()
            .and_then(|e| e.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("mp3");

        let file_name = self.choose_library_song_filename(track, &t_key, ext);
        let final_path = self.library_download_dir().join(&file_name);
        let part_path = self
            .library_download_dir()
            .join(format!("{}.{}.part", file_name, uuid::Uuid::new_v4().simple()));

        let size_bytes = fs::copy(&src_path, &part_path).ok()?;
        if size_bytes == 0 {
            let _ = fs::remove_file(&part_path);
            return None;
        }
        if fs::rename(&part_path, &final_path).is_err() {
            let _ = fs::remove_file(&part_path);
            return None;
        }

        let now = now_epoch_secs();
        let lib_entry = CachedAudioEntry {
            cache_key: t_key.clone(),
            track_key: t_key.clone(),
            track: track.clone(),
            requested_quality: best_regular.requested_quality,
            actual_quality: best_regular.actual_quality,
            actual_source: best_regular.actual_source,
            file_name,
            size_bytes,
            created_at: now,
            last_accessed_at: now,
            play_count: best_regular.play_count.max(1),
        };

        if let Ok(mut guard) = self.library_index.write() {
            guard.tracks.insert(t_key, lib_entry.clone());
        }
        let _ = self.persist_library_index();
        Some(lib_entry)
    }

    pub fn promote_tracks_from_regular_cache(&self, tracks: &[Track]) -> usize {
        let mut promoted = 0usize;
        for track in tracks {
            if !self.has_library_audio(track) && self.promote_from_regular_cache(track).is_some() {
                promoted += 1;
            }
        }
        promoted
    }

    /// Spawn a background task to download a track into the independent, unlimited library download cache.
    pub fn schedule_library_audio_cache(
        &self,
        track: Track,
        requested_quality: String,
        actual_quality: String,
        actual_source: String,
        url: String,
        headers: HashMap<String, String>,
    ) {
        if track.source.eq_ignore_ascii_case("local")
            || actual_source.eq_ignore_ascii_case("itunes")
            || (!url.starts_with("http://") && !url.starts_with("https://"))
        {
            return;
        }

        let t_key = make_track_key(&track);
        if self.has_library_audio(&track) {
            return;
        }

        {
            let mut inflight = match self.library_in_flight.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            if !inflight.insert(t_key.clone()) {
                return;
            }
        }

        let mgr = self.clone();
        tokio::spawn(async move {
            let _ = mgr
                .download_and_store_library_audio(
                    t_key.clone(),
                    track,
                    requested_quality,
                    actual_quality,
                    actual_source,
                    url,
                    headers,
                )
                .await;
            if let Ok(mut inflight) = mgr.library_in_flight.lock() {
                inflight.remove(&t_key);
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    async fn download_and_store_library_audio(
        &self,
        t_key: String,
        track: Track,
        requested_quality: String,
        actual_quality: String,
        actual_source: String,
        url: String,
        headers: HashMap<String, String>,
    ) -> Result<CachedAudioEntry, String> {
        let _permit = self
            .download_sem
            .acquire()
            .await
            .map_err(|e| format!("Library cache semaphore closed: {e}"))?;

        if let Some((_, existing)) = self.lookup_library_audio(&track) {
            return Ok(existing);
        }

        // Fast path: if regular cache already finished downloading while we waited, promote it
        if let Some(promoted) = self.promote_from_regular_cache(&track) {
            return Ok(promoted);
        }

        let mut req = self.client.get(&url);
        let mut has_ua = false;
        for (k, v) in &headers {
            if k.eq_ignore_ascii_case("user-agent") {
                has_ua = true;
            }
            req = req.header(k.as_str(), v.as_str());
        }
        if !has_ua {
            req = req.header(
                "User-Agent",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36",
            );
        }

        let resp = req
            .send()
            .await
            .map_err(|e| format!("Library cache download failed: {e}"))?;

        if !resp.status().is_success() {
            return Err(format!("Library cache HTTP status {}", resp.status()));
        }

        let content_type = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_ascii_lowercase();

        if content_type.contains("text/html")
            || content_type.contains("application/json")
            || content_type.contains("text/plain")
        {
            return Err(format!(
                "Upstream returned non-audio content-type: {content_type}"
            ));
        }

        let expected_len = resp
            .headers()
            .get(reqwest::header::CONTENT_LENGTH)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok());

        let ext = infer_audio_ext(&url, &content_type, &actual_quality);
        let file_name = self.choose_library_song_filename(&track, &t_key, ext);
        let final_path = self.library_download_dir().join(&file_name);
        let part_path = self
            .library_download_dir()
            .join(format!("{}.{}.part", file_name, uuid::Uuid::new_v4().simple()));

        let mut file = tokio::fs::File::create(&part_path)
            .await
            .map_err(|e| format!("Create library cache part file failed: {e}"))?;

        let mut written: u64 = 0;
        let mut stream = resp.bytes_stream();
        let mut stream_err: Option<String> = None;

        while let Some(chunk) = stream.next().await {
            match chunk {
                Ok(bytes) => {
                    if let Err(e) = file.write_all(&bytes).await {
                        stream_err = Some(format!("Write part failed: {e}"));
                        break;
                    }
                    written += bytes.len() as u64;
                }
                Err(e) => {
                    stream_err = Some(format!("Read stream failed: {e}"));
                    break;
                }
            }
        }

        if let Some(err) = stream_err {
            drop(file);
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err(err);
        }

        if let Err(e) = file.flush().await {
            drop(file);
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err(format!("Flush part failed: {e}"));
        }
        drop(file);

        if written < MIN_REMOTE_AUDIO_BYTES {
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err(format!("Downloaded audio too small ({written} bytes)"));
        }

        if let Some(exp) = expected_len {
            if exp > 0 && written != exp {
                let _ = tokio::fs::remove_file(&part_path).await;
                return Err(format!(
                    "Incomplete audio download ({written} / {exp} bytes)"
                ));
            }
        }

        // Verify the track is still in favorites/playlists before committing (in case user unfavorited mid-download)
        let still_in_library = self
            .protected_library_keys
            .read()
            .map(|g| g.is_empty() || g.contains(&t_key))
            .unwrap_or(true);
        if !still_in_library {
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err("Track removed from favorites/playlists during download".to_string());
        }

        if let Err(e) = tokio::fs::rename(&part_path, &final_path).await {
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err(format!("Commit library cache song file failed: {e}"));
        }

        let now = now_epoch_secs();
        let entry = CachedAudioEntry {
            cache_key: t_key.clone(),
            track_key: t_key.clone(),
            track,
            requested_quality,
            actual_quality,
            actual_source,
            file_name,
            size_bytes: written,
            created_at: now,
            last_accessed_at: now,
            play_count: 1,
        };

        {
            let mut guard = self.library_index.write().map_err(|e| e.to_string())?;
            guard.tracks.insert(t_key, entry.clone());
        }
        let _ = self.persist_library_index();
        Ok(entry)
    }

    #[doc(hidden)]
    pub fn store_library_audio_bytes_sync(
        &self,
        track: Track,
        requested_quality: &str,
        actual_quality: &str,
        actual_source: &str,
        ext: &str,
        bytes: &[u8],
    ) -> Result<CachedAudioEntry, String> {
        let t_key = make_track_key(&track);
        let file_name = self.choose_library_song_filename(&track, &t_key, ext);
        let final_path = self.library_download_dir().join(&file_name);
        fs::write(&final_path, bytes).map_err(|e| e.to_string())?;

        let now = now_epoch_secs();
        let entry = CachedAudioEntry {
            cache_key: t_key.clone(),
            track_key: t_key.clone(),
            track,
            requested_quality: requested_quality.to_string(),
            actual_quality: actual_quality.to_string(),
            actual_source: actual_source.to_string(),
            file_name,
            size_bytes: bytes.len() as u64,
            created_at: now,
            last_accessed_at: now,
            play_count: 1,
        };

        {
            let mut guard = self.library_index.write().map_err(|e| e.to_string())?;
            guard.tracks.insert(t_key, entry.clone());
        }
        self.persist_library_index()?;
        Ok(entry)
    }

    fn choose_library_song_filename(&self, track: &Track, track_key: &str, ext: &str) -> String {
        let raw_base = if track.artist.trim().is_empty() {
            track.name.trim().to_string()
        } else {
            format!("{} - {}", track.artist.trim(), track.name.trim())
        };
        let base = sanitize_song_filename(&raw_base);
        let candidate = format!("{base}.{ext}");

        let occupied_by_other = self
            .library_index
            .read()
            .map(|guard| {
                guard.tracks.iter().any(|(k, e)| {
                    k != track_key && e.file_name.eq_ignore_ascii_case(&candidate)
                })
            })
            .unwrap_or(false);

        if !occupied_by_other {
            let owned_by_self = self
                .library_index
                .read()
                .map(|guard| {
                    guard
                        .tracks
                        .get(track_key)
                        .is_some_and(|e| e.file_name.eq_ignore_ascii_case(&candidate))
                })
                .unwrap_or(false);
            if owned_by_self || !self.library_download_dir().join(&candidate).exists() {
                return candidate;
            }
        }

        let safe_id = sanitize_song_filename(&format!("{}_{}", track.source, track.id));
        format!("{base} [{safe_id}].{ext}")
    }

    /// Single-pass O(N) adoption of pre-existing audio files in `library_download_dir`
    /// whose index metadata was missing or wiped across reinstall/restore.
    pub fn adopt_existing_library_files(&self, tracks: &[Track]) -> usize {
        if tracks.is_empty() {
            return 0;
        }
        let Ok(read_dir) = fs::read_dir(&self.library_download_dir()) else {
            return 0;
        };

        struct DiskCandidate {
            file_name: String,
            size_bytes: u64,
        }

        let mut candidates = Vec::new();
        let mut by_stem: HashMap<String, Vec<usize>> = HashMap::new();

        for entry in read_dir.flatten() {
            let path = entry.path();
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if !meta.is_file() || meta.len() < MIN_REMOTE_AUDIO_BYTES {
                continue;
            }
            let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if !is_supported_audio_filename(file_name) {
                continue;
            }
            let stem_clean = strip_song_extension_and_tag(file_name);
            let stem_norm = normalize_cache_match_key(&stem_clean);
            let idx = candidates.len();
            candidates.push(DiskCandidate {
                file_name: file_name.to_string(),
                size_bytes: meta.len(),
            });
            if !stem_norm.is_empty() {
                by_stem.entry(stem_norm).or_default().push(idx);
            }
        }

        if candidates.is_empty() {
            return 0;
        }

        let Ok(mut guard) = self.library_index.write() else {
            return 0;
        };

        let mut used_files: HashSet<String> = guard
            .tracks
            .values()
            .map(|e| e.file_name.to_ascii_lowercase())
            .collect();

        let now = now_epoch_secs();
        let mut adopted = 0usize;

        for track in tracks {
            if track.source.eq_ignore_ascii_case("local") {
                continue;
            }
            let t_key = make_track_key(track);
            if guard
                .tracks
                .get(&t_key)
                .is_some_and(|e| is_valid_file(&self.library_download_dir().join(&e.file_name)))
            {
                continue;
            }

            let title = track.name.trim();
            let artist = track.artist.trim();
            let primary_artist = artist
                .split(&['/', ',', '、', '&'][..])
                .next()
                .map(str::trim)
                .unwrap_or("");

            let mut stems = Vec::new();
            if !artist.is_empty() {
                stems.push(normalize_cache_match_key(&format!("{artist} - {title}")));
                stems.push(normalize_cache_match_key(&sanitize_song_filename(&format!(
                    "{artist} - {title}"
                ))));
                stems.push(normalize_cache_match_key(&format!("{title} - {artist}")));
            }
            if !primary_artist.is_empty() && primary_artist != artist {
                stems.push(normalize_cache_match_key(&format!(
                    "{primary_artist} - {title}"
                )));
            }

            let mut matched_idx: Option<usize> = None;
            for stem in stems {
                if stem.is_empty() {
                    continue;
                }
                if let Some(hits) = by_stem.get(&stem) {
                    if let Some(&best_i) = hits
                        .iter()
                        .filter(|&&i| !used_files.contains(&candidates[i].file_name.to_ascii_lowercase()))
                        .max_by_key(|&&i| candidates[i].size_bytes)
                    {
                        matched_idx = Some(best_i);
                        break;
                    }
                }
            }

            if matched_idx.is_none() {
                let title_norm = normalize_cache_match_key(title);
                if title_norm.chars().count() >= 2 {
                    if let Some(hits) = by_stem.get(&title_norm) {
                        let unused: Vec<usize> = hits
                            .iter()
                            .copied()
                            .filter(|&i| !used_files.contains(&candidates[i].file_name.to_ascii_lowercase()))
                            .collect();
                        if unused.len() == 1 {
                            matched_idx = Some(unused[0]);
                        }
                    }
                }
            }

            if let Some(i) = matched_idx {
                let cand = &candidates[i];
                let quality = if cand.file_name.to_ascii_lowercase().ends_with(".flac") {
                    "flac".to_string()
                } else {
                    "320k".to_string()
                };
                used_files.insert(cand.file_name.to_ascii_lowercase());
                guard.tracks.insert(
                    t_key.clone(),
                    CachedAudioEntry {
                        cache_key: t_key,
                        track_key: make_track_key(track),
                        track: track.clone(),
                        requested_quality: quality.clone(),
                        actual_quality: quality,
                        actual_source: track.source.clone(),
                        file_name: cand.file_name.clone(),
                        size_bytes: cand.size_bytes,
                        created_at: now,
                        last_accessed_at: now,
                        play_count: 1,
                    },
                );
                adopted += 1;
            }
        }
        drop(guard);

        if adopted > 0 {
            let _ = self.persist_library_index();
        }
        adopted
    }

    /// Remove library download cache files for any track no longer in favorites or playlists.
    pub fn prune_library_downloads(&self, active_library_keys: &HashSet<String>) -> usize {
        let mut to_delete = Vec::new();
        if let Ok(mut guard) = self.library_index.write() {
            guard.tracks.retain(|k, entry| {
                if active_library_keys.contains(k) {
                    true
                } else {
                    to_delete.push(entry.file_name.clone());
                    false
                }
            });
        }
        let removed = to_delete.len();
        if removed > 0 {
            for fname in to_delete {
                let _ = fs::remove_file(self.library_download_dir().join(fname));
            }
            let _ = self.persist_library_index();
        }
        removed
    }

    pub fn list_library_audio_entries(&self) -> Vec<CachedAudioEntry> {
        let mut list: Vec<CachedAudioEntry> = self
            .library_index
            .read()
            .map(|g| g.tracks.values().cloned().collect())
            .unwrap_or_default();
        list.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        list
    }

    pub fn remove_library_audio_entry(&self, track_key: &str) -> Result<bool, String> {
        let file_name = {
            let mut guard = self.library_index.write().map_err(|e| e.to_string())?;
            guard.tracks.remove(track_key).map(|e| e.file_name)
        };
        if let Some(fname) = file_name {
            let _ = fs::remove_file(self.library_download_dir().join(fname));
            self.persist_library_index()?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub fn clear_library_downloads(&self) -> Result<(), String> {
        let files: Vec<String> = {
            let mut guard = self.library_index.write().map_err(|e| e.to_string())?;
            let names = guard.tracks.values().map(|e| e.file_name.clone()).collect();
            guard.tracks.clear();
            names
        };
        for fname in files {
            let _ = fs::remove_file(self.library_download_dir().join(fname));
        }
        self.persist_library_index()
    }

    /// Spawn a background task to download and cache an audio stream without blocking playback.
    pub fn schedule_audio_cache(
        &self,
        track: Track,
        requested_quality: String,
        actual_quality: String,
        actual_source: String,
        url: String,
        headers: HashMap<String, String>,
        max_cache_mb: u64,
    ) {
        if track.source.eq_ignore_ascii_case("local")
            || actual_source.eq_ignore_ascii_case("itunes")
            || !url.starts_with("http://") && !url.starts_with("https://")
        {
            return;
        }

        let cache_key = make_audio_cache_key(&track.source, &track.id, &requested_quality);
        if self.has_audio_cached(&track, &requested_quality) {
            return;
        }

        {
            let mut inflight = match self.in_flight.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            if !inflight.insert(cache_key.clone()) {
                return;
            }
        }

        let mgr = self.clone();
        tokio::spawn(async move {
            let _ = mgr
                .download_and_store_audio(
                    cache_key.clone(),
                    track,
                    requested_quality,
                    actual_quality,
                    actual_source,
                    url,
                    headers,
                    max_cache_mb,
                )
                .await;
            if let Ok(mut inflight) = mgr.in_flight.lock() {
                inflight.remove(&cache_key);
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    async fn download_and_store_audio(
        &self,
        cache_key: String,
        track: Track,
        requested_quality: String,
        actual_quality: String,
        actual_source: String,
        url: String,
        headers: HashMap<String, String>,
        max_cache_mb: u64,
    ) -> Result<CachedAudioEntry, String> {
        let _permit = self
            .download_sem
            .acquire()
            .await
            .map_err(|e| format!("Cache semaphore closed: {e}"))?;

        // Re-check in case another task completed while waiting for permit
        if let Some((_, existing)) = self.lookup_audio(&track, &requested_quality) {
            return Ok(existing);
        }

        let mut req = self.client.get(&url);
        let mut has_ua = false;
        for (k, v) in &headers {
            if k.eq_ignore_ascii_case("user-agent") {
                has_ua = true;
            }
            req = req.header(k.as_str(), v.as_str());
        }
        if !has_ua {
            req = req.header(
                "User-Agent",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36",
            );
        }

        let resp = req
            .send()
            .await
            .map_err(|e| format!("Cache download failed: {e}"))?;

        if !resp.status().is_success() {
            return Err(format!("Cache HTTP status {}", resp.status()));
        }

        let content_type = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_ascii_lowercase();

        if content_type.contains("text/html")
            || content_type.contains("application/json")
            || content_type.contains("text/plain")
        {
            return Err(format!(
                "Upstream returned non-audio content-type: {content_type}"
            ));
        }

        let expected_len = resp
            .headers()
            .get(reqwest::header::CONTENT_LENGTH)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok());

        let ext = infer_audio_ext(&url, &content_type, &actual_quality);
        let file_name = format!("{cache_key}.{ext}");
        let final_path = self.audio_dir().join(&file_name);
        let part_path = self
            .audio_dir()
            .join(format!("{cache_key}.{ext}.{}.part", uuid::Uuid::new_v4().simple()));

        let mut file = tokio::fs::File::create(&part_path)
            .await
            .map_err(|e| format!("Create part file failed: {e}"))?;

        let mut written: u64 = 0;
        let mut stream = resp.bytes_stream();
        let mut stream_err: Option<String> = None;

        while let Some(chunk) = stream.next().await {
            match chunk {
                Ok(bytes) => {
                    if let Err(e) = file.write_all(&bytes).await {
                        stream_err = Some(format!("Write part failed: {e}"));
                        break;
                    }
                    written += bytes.len() as u64;
                }
                Err(e) => {
                    stream_err = Some(format!("Read stream failed: {e}"));
                    break;
                }
            }
        }

        if let Some(err) = stream_err {
            drop(file);
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err(err);
        }

        if let Err(e) = file.flush().await {
            drop(file);
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err(format!("Flush part failed: {e}"));
        }
        drop(file);

        if written < MIN_REMOTE_AUDIO_BYTES {
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err(format!("Downloaded audio too small ({written} bytes)"));
        }

        if let Some(exp) = expected_len {
            if exp > 0 && written != exp {
                let _ = tokio::fs::remove_file(&part_path).await;
                return Err(format!(
                    "Incomplete audio download ({written} / {exp} bytes)"
                ));
            }
        }

        if let Err(e) = tokio::fs::rename(&part_path, &final_path).await {
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err(format!("Commit cache file failed: {e}"));
        }

        let now = now_epoch_secs();
        let entry = CachedAudioEntry {
            cache_key: cache_key.clone(),
            track_key: make_track_key(&track),
            track,
            requested_quality,
            actual_quality,
            actual_source,
            file_name,
            size_bytes: written,
            created_at: now,
            last_accessed_at: now,
            play_count: 1,
        };

        {
            let mut guard = self.index.write().map_err(|e| e.to_string())?;
            guard.audio.insert(cache_key, entry.clone());
        }
        let _ = self.persist_index();

        if max_cache_mb > 0 {
            self.evict_to_limit(max_cache_mb * 1024 * 1024);
        }

        Ok(entry)
    }

    /// Directly store audio bytes into cache (used by tests or synchronous cache writes).
    #[doc(hidden)]
    pub fn store_audio_bytes_sync(
        &self,
        track: Track,
        requested_quality: &str,
        actual_quality: &str,
        actual_source: &str,
        ext: &str,
        bytes: &[u8],
        max_cache_mb: u64,
    ) -> Result<CachedAudioEntry, String> {
        let cache_key = make_audio_cache_key(&track.source, &track.id, requested_quality);
        let file_name = format!("{cache_key}.{ext}");
        let final_path = self.audio_dir().join(&file_name);
        fs::write(&final_path, bytes).map_err(|e| e.to_string())?;

        let now = now_epoch_secs();
        let entry = CachedAudioEntry {
            cache_key: cache_key.clone(),
            track_key: make_track_key(&track),
            track,
            requested_quality: requested_quality.to_string(),
            actual_quality: actual_quality.to_string(),
            actual_source: actual_source.to_string(),
            file_name,
            size_bytes: bytes.len() as u64,
            created_at: now,
            last_accessed_at: now,
            play_count: 1,
        };

        {
            let mut guard = self.index.write().map_err(|e| e.to_string())?;
            guard.audio.insert(cache_key, entry.clone());
        }
        self.persist_index()?;

        if max_cache_mb > 0 {
            self.evict_to_limit(max_cache_mb * 1024 * 1024);
        }

        Ok(entry)
    }

    pub fn invalidate_track_audio(&self, track: &Track) {
        let t_key = make_track_key(track);
        let mut to_delete = Vec::new();
        if let Ok(mut guard) = self.index.write() {
            guard.audio.retain(|_, entry| {
                if entry.track_key == t_key {
                    to_delete.push(entry.file_name.clone());
                    false
                } else {
                    true
                }
            });
        }
        for fname in to_delete {
            let _ = fs::remove_file(self.audio_dir().join(fname));
        }
        let _ = self.persist_index();

        // Also invalidate library download cache entry when explicitly re-parsing or recovering from corrupt audio
        let _ = self.remove_library_audio_entry(&t_key);
    }

    pub fn evict_to_limit(&self, max_bytes: u64) {
        if max_bytes == 0 {
            return;
        }
        let protected = self
            .protected_track_key
            .read()
            .ok()
            .and_then(|g| g.clone());
        let lib_protected = self
            .protected_library_keys
            .read()
            .map(|g| g.clone())
            .unwrap_or_default();

        let mut removed_files = Vec::new();
        {
            let Ok(mut guard) = self.index.write() else {
                return;
            };
            let mut total: u64 = guard.audio.values().map(|e| e.size_bytes).sum();
            if total <= max_bytes {
                return;
            }

            // Phase 1: Evict non-library entries first (least-recently-used)
            let mut non_lib: Vec<(String, u64, u64, String)> = guard
                .audio
                .iter()
                .filter(|(_, e)| {
                    protected.as_deref() != Some(e.track_key.as_str())
                        && !lib_protected.contains(&e.track_key)
                })
                .map(|(k, e)| (k.clone(), e.last_accessed_at, e.size_bytes, e.file_name.clone()))
                .collect();
            non_lib.sort_by_key(|(_, ts, _, _)| *ts);

            for (key, _, size, fname) in non_lib {
                if total <= max_bytes {
                    break;
                }
                if guard.audio.remove(&key).is_some() {
                    total = total.saturating_sub(size);
                    removed_files.push(fname);
                }
            }

            // Phase 2: Only if library tracks alone still exceed limit, evict them by LRU
            if total > max_bytes && !lib_protected.is_empty() {
                let mut lib_candidates: Vec<(String, u64, u64, String)> = guard
                    .audio
                    .iter()
                    .filter(|(_, e)| {
                        protected.as_deref() != Some(e.track_key.as_str())
                            && lib_protected.contains(&e.track_key)
                    })
                    .map(|(k, e)| (k.clone(), e.last_accessed_at, e.size_bytes, e.file_name.clone()))
                    .collect();
                lib_candidates.sort_by_key(|(_, ts, _, _)| *ts);

                for (key, _, size, fname) in lib_candidates {
                    if total <= max_bytes {
                        break;
                    }
                    if guard.audio.remove(&key).is_some() {
                        total = total.saturating_sub(size);
                        removed_files.push(fname);
                    }
                }
            }
        }

        if !removed_files.is_empty() {
            for fname in removed_files {
                let _ = fs::remove_file(self.audio_dir().join(fname));
            }
            let _ = self.persist_index();
        }
    }

    /* ---- Lyrics Cache ---- */

    pub fn lookup_lyric(&self, track: &Track) -> Option<LyricData> {
        let l_key = make_lyric_cache_key(&track.source, &track.id);
        let file_name = {
            let guard = self.index.read().ok()?;
            guard.lyrics.get(&l_key)?.file_name.clone()
        };
        let path = self.lyrics_dir().join(&file_name);
        let content = fs::read_to_string(&path).ok()?;
        let data: LyricData = serde_json::from_str(&content).ok()?;
        if data.lyric.trim().is_empty() {
            return None;
        }

        if let Ok(mut guard) = self.index.write() {
            if let Some(entry) = guard.lyrics.get_mut(&l_key) {
                entry.last_accessed_at = now_epoch_secs();
            }
        }
        let _ = self.persist_index();
        Some(data)
    }

    pub fn save_lyric(&self, track: &Track, data: &LyricData) -> Result<(), String> {
        if data.lyric.trim().is_empty() {
            return Ok(());
        }
        let l_key = make_lyric_cache_key(&track.source, &track.id);
        let file_name = format!("{l_key}.json");
        let path = self.lyrics_dir().join(&file_name);
        let bytes = serde_json::to_vec(data).map_err(|e| e.to_string())?;
        atomic_write(&path, &bytes)?;

        let now = now_epoch_secs();
        let entry = CachedLyricEntry {
            lyric_key: l_key.clone(),
            track_key: make_track_key(track),
            file_name,
            size_bytes: bytes.len() as u64,
            created_at: now,
            last_accessed_at: now,
        };

        {
            let mut guard = self.index.write().map_err(|e| e.to_string())?;
            guard.lyrics.insert(l_key, entry);
        }
        self.persist_index()
    }

    /* ---- API Metadata In-Memory TTL Cache ---- */

    pub fn get_cached_charts(&self, source: &str) -> Option<Vec<ChartInfo>> {
        let guard = self.api_cache.read().ok()?;
        let (ts, val) = guard.charts.get(source)?;
        if ts.elapsed() < CHARTS_TTL {
            Some(val.clone())
        } else {
            None
        }
    }

    pub fn put_cached_charts(&self, source: &str, data: Vec<ChartInfo>) {
        if let Ok(mut guard) = self.api_cache.write() {
            guard.charts.insert(source.to_string(), (Instant::now(), data));
        }
    }

    pub fn get_cached_hot_playlists(&self, key: &str) -> Option<Vec<PlaylistSummary>> {
        let guard = self.api_cache.read().ok()?;
        let (ts, val) = guard.hot_playlists.get(key)?;
        if ts.elapsed() < PLAYLISTS_TTL {
            Some(val.clone())
        } else {
            None
        }
    }

    pub fn put_cached_hot_playlists(&self, key: String, data: Vec<PlaylistSummary>) {
        if let Ok(mut guard) = self.api_cache.write() {
            if guard.hot_playlists.len() >= MAX_LIST_CACHE_ENTRIES {
                guard.hot_playlists.clear();
            }
            guard.hot_playlists.insert(key, (Instant::now(), data));
        }
    }

    pub fn get_cached_chart_tracks(&self, key: &str) -> Option<SearchResult> {
        let guard = self.api_cache.read().ok()?;
        let (ts, val) = guard.chart_tracks.get(key)?;
        if ts.elapsed() < TRACKS_TTL {
            Some(val.clone())
        } else {
            None
        }
    }

    pub fn put_cached_chart_tracks(&self, key: String, data: SearchResult) {
        if let Ok(mut guard) = self.api_cache.write() {
            if guard.chart_tracks.len() >= MAX_LIST_CACHE_ENTRIES {
                guard.chart_tracks.clear();
            }
            guard.chart_tracks.insert(key, (Instant::now(), data));
        }
    }

    pub fn get_cached_playlist_tracks(&self, key: &str) -> Option<PlaylistDetail> {
        let guard = self.api_cache.read().ok()?;
        let (ts, val) = guard.playlist_tracks.get(key)?;
        if ts.elapsed() < TRACKS_TTL {
            Some(val.clone())
        } else {
            None
        }
    }

    pub fn put_cached_playlist_tracks(&self, key: String, data: PlaylistDetail) {
        if let Ok(mut guard) = self.api_cache.write() {
            if guard.playlist_tracks.len() >= MAX_LIST_CACHE_ENTRIES {
                guard.playlist_tracks.clear();
            }
            guard.playlist_tracks.insert(key, (Instant::now(), data));
        }
    }

    pub fn get_cached_search(&self, key: &str) -> Option<SearchResult> {
        let guard = self.api_cache.read().ok()?;
        let (ts, val) = guard.search.get(key)?;
        if ts.elapsed() < SEARCH_TTL {
            Some(val.clone())
        } else {
            None
        }
    }

    pub fn put_cached_search(&self, key: String, data: SearchResult) {
        if let Ok(mut guard) = self.api_cache.write() {
            if guard.search.len() >= MAX_SEARCH_CACHE_ENTRIES {
                let now = Instant::now();
                guard.search.retain(|_, (t, _)| now.duration_since(*t) < SEARCH_TTL);
                if guard.search.len() >= MAX_SEARCH_CACHE_ENTRIES {
                    if let Some(oldest) = guard
                        .search
                        .iter()
                        .min_by_key(|(_, (t, _))| *t)
                        .map(|(k, _)| k.clone())
                    {
                        guard.search.remove(&oldest);
                    }
                }
            }
            guard.search.insert(key, (Instant::now(), data));
        }
    }

    /* ---- Inspection & Cleanup ---- */

    pub fn get_stats(&self, cache_enabled: bool, max_cache_mb: u64) -> CacheStats {
        self.get_stats_full(cache_enabled, max_cache_mb, true)
    }

    pub fn get_stats_full(
        &self,
        cache_enabled: bool,
        max_cache_mb: u64,
        library_download_enabled: bool,
    ) -> CacheStats {
        let (audio_count, audio_bytes, lyric_count, lyric_bytes) = {
            if let Ok(guard) = self.index.read() {
                let a_cnt = guard.audio.len();
                let a_bytes: u64 = guard.audio.values().map(|e| e.size_bytes).sum();
                let l_cnt = guard.lyrics.len();
                let l_bytes: u64 = guard.lyrics.values().map(|e| e.size_bytes).sum();
                (a_cnt, a_bytes, l_cnt, l_bytes)
            } else {
                (0, 0, 0, 0)
            }
        };
        let (library_download_count, library_download_bytes) = {
            if let Ok(guard) = self.library_index.read() {
                let cnt = guard.tracks.len();
                let bytes: u64 = guard.tracks.values().map(|e| e.size_bytes).sum();
                (cnt, bytes)
            } else {
                (0, 0)
            }
        };
        let api_entry_count = self
            .api_cache
            .read()
            .map(|g| g.entry_count())
            .unwrap_or(0);

        CacheStats {
            audio_count,
            audio_bytes,
            lyric_count,
            lyric_bytes,
            api_entry_count,
            total_bytes: audio_bytes.saturating_add(lyric_bytes),
            max_bytes: max_cache_mb.saturating_mul(1024 * 1024),
            cache_dir: self.cache_dir().to_string_lossy().to_string(),
            cache_enabled,
            library_download_count,
            library_download_bytes,
            library_download_dir: self.library_download_dir().to_string_lossy().to_string(),
            library_download_enabled,
        }
    }

    pub fn list_audio_entries(&self) -> Vec<CachedAudioEntry> {
        let mut list: Vec<CachedAudioEntry> = self
            .index
            .read()
            .map(|g| g.audio.values().cloned().collect())
            .unwrap_or_default();
        list.sort_by(|a, b| b.last_accessed_at.cmp(&a.last_accessed_at));
        list
    }

    pub fn remove_audio_entry(&self, cache_key: &str) -> Result<bool, String> {
        let file_name = {
            let mut guard = self.index.write().map_err(|e| e.to_string())?;
            guard.audio.remove(cache_key).map(|e| e.file_name)
        };
        if let Some(fname) = file_name {
            let _ = fs::remove_file(self.audio_dir().join(fname));
            self.persist_index()?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub fn clear(&self, scope: &str) -> Result<(), String> {
        self.clear_with_protected(scope, None)
    }

    pub fn clear_with_protected(
        &self,
        scope: &str,
        keep_library_keys: Option<&HashSet<String>>,
    ) -> Result<(), String> {
        let keep = keep_library_keys.filter(|s| !s.is_empty());
        match scope.trim().to_ascii_lowercase().as_str() {
            "audio" => {
                if let Some(keep_set) = keep {
                    let mut to_delete = Vec::new();
                    if let Ok(mut guard) = self.index.write() {
                        guard.audio.retain(|_, entry| {
                            if keep_set.contains(&entry.track_key) {
                                true
                            } else {
                                to_delete.push(entry.file_name.clone());
                                false
                            }
                        });
                    }
                    for fname in to_delete {
                        let _ = fs::remove_file(self.audio_dir().join(fname));
                    }
                } else {
                    clear_directory(&self.audio_dir());
                    if let Ok(mut guard) = self.index.write() {
                        guard.audio.clear();
                    }
                }
                self.persist_index()?;
            }
            "lyrics" => {
                clear_directory(&self.lyrics_dir());
                if let Ok(mut guard) = self.index.write() {
                    guard.lyrics.clear();
                }
                self.persist_index()?;
            }
            "api" => {
                if let Ok(mut guard) = self.api_cache.write() {
                    guard.clear();
                }
            }
            "library_downloads" => {
                self.clear_library_downloads()?;
            }
            _ => {
                if let Some(keep_set) = keep {
                    let mut audio_del = Vec::new();
                    let mut lyric_del = Vec::new();
                    if let Ok(mut guard) = self.index.write() {
                        guard.audio.retain(|_, entry| {
                            if keep_set.contains(&entry.track_key) {
                                true
                            } else {
                                audio_del.push(entry.file_name.clone());
                                false
                            }
                        });
                        guard.lyrics.retain(|_, entry| {
                            if keep_set.contains(&entry.track_key) {
                                true
                            } else {
                                lyric_del.push(entry.file_name.clone());
                                false
                            }
                        });
                    }
                    for fname in audio_del {
                        let _ = fs::remove_file(self.audio_dir().join(fname));
                    }
                    for fname in lyric_del {
                        let _ = fs::remove_file(self.lyrics_dir().join(fname));
                    }
                } else {
                    clear_directory(&self.audio_dir());
                    clear_directory(&self.lyrics_dir());
                    if let Ok(mut guard) = self.index.write() {
                        guard.audio.clear();
                        guard.lyrics.clear();
                    }
                }
                if let Ok(mut guard) = self.api_cache.write() {
                    guard.clear();
                }
                self.persist_index()?;
            }
        }
        Ok(())
    }

    fn persist_index(&self) -> Result<(), String> {
        let snapshot = self
            .index
            .read()
            .map_err(|e| e.to_string())?
            .clone();
        let bytes = serde_json::to_vec_pretty(&snapshot).map_err(|e| e.to_string())?;
        atomic_write(&self.index_path(), &bytes)
    }

    fn persist_library_index(&self) -> Result<(), String> {
        let snapshot = self
            .library_index
            .read()
            .map_err(|e| e.to_string())?
            .clone();
        let bytes = serde_json::to_vec_pretty(&snapshot).map_err(|e| e.to_string())?;
        atomic_write(&self.library_index_path(), &bytes)
    }
}

pub fn make_track_key(track: &Track) -> String {
    format!("{}:{}", track.source, track.id)
}

pub fn make_audio_cache_key(source: &str, track_id: &str, quality: &str) -> String {
    let mut hasher = Md5::new();
    hasher.update(source.trim().to_ascii_lowercase().as_bytes());
    hasher.update(b"|");
    hasher.update(track_id.trim().as_bytes());
    hasher.update(b"|");
    hasher.update(quality.trim().to_ascii_lowercase().as_bytes());
    format!("{:x}", hasher.finalize())
}

pub fn make_lyric_cache_key(source: &str, track_id: &str) -> String {
    let mut hasher = Md5::new();
    // Bump prefix version so stale pre-fix cached lyrics lacking `tlyric` are refreshed.
    hasher.update(b"lyric_v2|");
    hasher.update(source.trim().to_ascii_lowercase().as_bytes());
    hasher.update(b"|");
    hasher.update(track_id.trim().as_bytes());
    format!("{:x}", hasher.finalize())
}

pub fn quality_rank(q: &str) -> u8 {
    match q.trim().to_ascii_lowercase().as_str() {
        "128k" => 1,
        "320k" | "hq" => 2,
        "flac" | "sq" | "wav" | "ape" => 3,
        "flac24bit" | "hires" | "hi-res" => 4,
        _ => 2,
    }
}

fn infer_audio_ext(url: &str, content_type: &str, quality: &str) -> &'static str {
    let ct = content_type.to_ascii_lowercase();
    if ct.contains("flac") {
        return "flac";
    }
    if ct.contains("mp4") || ct.contains("m4a") || ct.contains("aac") {
        return "m4a";
    }
    if ct.contains("ogg") {
        return "ogg";
    }
    if ct.contains("opus") {
        return "opus";
    }
    if ct.contains("wav") {
        return "wav";
    }
    let clean = url.split('?').next().unwrap_or(url).to_ascii_lowercase();
    for ext in ["flac", "m4a", "aac", "ogg", "opus", "wav", "mp3"] {
        if clean.ends_with(&format!(".{ext}")) {
            return ext;
        }
    }
    if quality.eq_ignore_ascii_case("flac") || quality.eq_ignore_ascii_case("flac24bit") {
        "flac"
    } else {
        "mp3"
    }
}

fn is_valid_file(path: &Path) -> bool {
    fs::metadata(path)
        .map(|m| m.is_file() && m.len() > 0)
        .unwrap_or(false)
}

fn read_index(path: &Path) -> CacheIndex {
    let Ok(text) = fs::read_to_string(path) else {
        return CacheIndex::default();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

fn read_library_index(path: &Path) -> LibraryDownloadIndex {
    let Ok(text) = fs::read_to_string(path) else {
        return LibraryDownloadIndex::default();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

fn prune_missing_files(index: &mut CacheIndex, audio_dir: &Path, lyrics_dir: &Path) -> bool {
    let a_before = index.audio.len();
    index
        .audio
        .retain(|_, entry| is_valid_file(&audio_dir.join(&entry.file_name)));
    let l_before = index.lyrics.len();
    index
        .lyrics
        .retain(|_, entry| is_valid_file(&lyrics_dir.join(&entry.file_name)));
    index.audio.len() != a_before || index.lyrics.len() != l_before
}

fn prune_missing_library_files(index: &mut LibraryDownloadIndex, dir: &Path) -> bool {
    let before = index.tracks.len();
    index
        .tracks
        .retain(|_, entry| is_valid_file(&dir.join(&entry.file_name)));
    index.tracks.len() != before
}

fn sanitize_song_filename(name: &str) -> String {
    let sanitized: String = name
        .chars()
        .map(|c| match c {
            '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            _ => c,
        })
        .collect();
    let trimmed = sanitized.trim().trim_matches('.');
    if trimmed.is_empty() {
        "Aria_Track".to_string()
    } else {
        trimmed.chars().take(120).collect()
    }
}

fn is_supported_audio_filename(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    if lower.starts_with('.') || lower.ends_with(".part") || lower.ends_with(".tmp") {
        return false;
    }
    matches!(
        Path::new(&lower).extension().and_then(|e| e.to_str()),
        Some("mp3" | "flac" | "m4a" | "ogg" | "opus" | "wav" | "aac")
    )
}

fn strip_song_extension_and_tag(file_name: &str) -> String {
    let no_ext = file_name
        .rsplit_once('.')
        .map(|(stem, _)| stem)
        .unwrap_or(file_name)
        .trim();
    if let Some(open) = no_ext.rfind(" [") {
        if no_ext.ends_with(']') && no_ext.len().saturating_sub(open) <= 42 {
            // Cache tags look like " [wy_1001]" / " [lx_xxx_abc]" — the underscore is the
            // reliable marker, which keeps legitimate brackets such as "Song [Live]" intact.
            let inner = &no_ext[open + 2..no_ext.len() - 1];
            if !inner.is_empty() && inner.len() <= 40 && inner.contains('_') {
                return no_ext[..open].trim().to_string();
            }
        }
    }
    no_ext.to_string()
}

fn normalize_cache_match_key(raw: &str) -> String {
    raw.chars()
        .filter_map(|c| {
            if c.is_whitespace()
                || c.is_ascii_punctuation()
                || matches!(c, '·' | '•' | '—' | '–')
            {
                None
            } else {
                Some(c.to_ascii_lowercase())
            }
        })
        .collect()
}

/// Move (rename, falling back to copy+delete for cross-device moves) every file
/// directly inside `src` into `src`'s counterpart `dst`. Existing targets are never
/// overwritten. Returns `(moved, failed)`.
fn move_dir_contents(src: &Path, dst: &Path) -> (usize, usize) {
    let Ok(entries) = fs::read_dir(src) else {
        return (0, 0);
    };
    let mut moved = 0usize;
    let mut failed = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let Some(name) = path.file_name() else {
            continue;
        };
        let target = dst.join(name);
        if target.exists() {
            continue;
        }
        match move_file(&path, &target) {
            Ok(()) => moved += 1,
            Err(_) => failed += 1,
        }
    }
    (moved, failed)
}

fn move_file(src: &Path, dst: &Path) -> Result<(), String> {
    match fs::rename(src, dst) {
        Ok(()) => Ok(()),
        Err(_) => match fs::copy(src, dst) {
            Ok(_) => {
                let _ = fs::remove_file(src);
                Ok(())
            }
            Err(e) => Err(format!(
                "无法迁移 {} -> {}: {e}",
                src.display(),
                dst.display()
            )),
        },
    }
}

fn cleanup_orphan_part_files(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("part") {
            let _ = fs::remove_file(path);
        }
    }
}

fn clear_directory(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            let _ = fs::remove_file(path);
        }
    }
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create dir {}: {e}", parent.display()))?;
    }
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("cache.json");
    let tmp_path = path.with_file_name(format!("{file_name}.tmp.{}", uuid::Uuid::new_v4().simple()));
    fs::write(&tmp_path, bytes)
        .map_err(|e| format!("Failed to write temp file {}: {e}", tmp_path.display()))?;
    if let Err(e) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Failed to rename temp file: {e}"));
    }
    Ok(())
}
