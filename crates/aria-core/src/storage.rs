use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::models::{
    AppSettings, CopyMoveResult, DownloadRecord, LibraryState, LibrarySummary, LibraryTrackMatch,
    LxSourceMeta, PlayStats, PlaylistOverview, Track, TrackPlayStat, UserPlaylist,
};

pub fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Debug, Clone)]
pub struct Storage {
    base_dir: PathBuf,
    library: Arc<RwLock<LibraryState>>,
    downloads: Arc<RwLock<Vec<DownloadRecord>>>,
    lx_sources: Arc<RwLock<Vec<LxSourceMeta>>>,
    play_stats: Arc<RwLock<PlayStats>>,
}

impl Storage {
    pub fn default_base_dir() -> PathBuf {
        dirs::data_dir()
            .or_else(dirs::data_local_dir)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Aria")
    }

    pub fn new_default() -> Result<Self, String> {
        let base_dir = Self::default_base_dir();
        // 正式运行时下载目录默认落在系统「音乐/Aria」；其它入口（测试 / --data-dir）
        // 一律使用数据目录下的 downloads，避免测试把假音频写进用户真实音乐库。
        let default_download_dir = dirs::audio_dir()
            .map(|p| p.join("Aria"))
            .unwrap_or_else(|| base_dir.join("downloads"));
        Self::build(base_dir, default_download_dir)
    }

    pub fn new_in_dir(base_dir: PathBuf) -> Result<Self, String> {
        let default_download_dir = base_dir.join("downloads");
        Self::build(base_dir, default_download_dir)
    }

    pub fn new_in_dirs(base_dir: PathBuf, default_download_dir: PathBuf) -> Result<Self, String> {
        Self::build(base_dir, default_download_dir)
    }

    fn build(base_dir: PathBuf, default_download_dir: PathBuf) -> Result<Self, String> {
        fs::create_dir_all(&base_dir)
            .map_err(|e| format!("Failed to create storage dir {}: {e}", base_dir.display()))?;
        let lx_dir = base_dir.join("lx_sources");
        fs::create_dir_all(&lx_dir)
            .map_err(|e| format!("Failed to create lx_sources dir {}: {e}", lx_dir.display()))?;

        let library_path = base_dir.join("library.json");
        let mut library: LibraryState = read_json_or_default(&library_path)?;
        if library.settings.download_dir.trim().is_empty() {
            library.settings.download_dir = default_download_dir.to_string_lossy().to_string();
        }

        let downloads_path = base_dir.join("downloads.json");
        let raw_downloads: Vec<DownloadRecord> = read_json_or_default(&downloads_path)?;
        // 历史版本允许同名曲目重复落盘，这里在加载时做一次归一化：
        // 同一 track 或同一「歌手 - 歌名」只保留最近一次下载记录，避免「下载里出现两条屋顶」这类脏数据。
        let (downloads, downloads_changed) = dedupe_downloads(raw_downloads);
        if downloads_changed {
            if let Ok(bytes) = serde_json::to_vec_pretty(&downloads) {
                let _ = atomic_write_bytes(&downloads_path, &bytes);
            }
        }

        let stats_path = base_dir.join("stats.json");
        let play_stats: PlayStats = read_json_or_default(&stats_path)?;

        let lx_index_path = lx_dir.join("index.json");
        let lx_sources: Vec<LxSourceMeta> = read_json_or_default(&lx_index_path)?;

        Ok(Self {
            base_dir,
            library: Arc::new(RwLock::new(library)),
            downloads: Arc::new(RwLock::new(downloads)),
            lx_sources: Arc::new(RwLock::new(lx_sources)),
            play_stats: Arc::new(RwLock::new(play_stats)),
        })
    }

    pub fn base_dir(&self) -> &Path {
        &self.base_dir
    }

    pub fn lx_sources_dir(&self) -> PathBuf {
        self.base_dir.join("lx_sources")
    }

    pub fn get_library(&self) -> LibraryState {
        self.library
            .read()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn get_settings(&self) -> AppSettings {
        self.library
            .read()
            .map(|g| g.settings.clone())
            .unwrap_or_default()
    }

    pub fn protected_library_track_keys(&self) -> HashSet<String> {
        let mut keys = HashSet::new();
        if let Ok(guard) = self.library.read() {
            for t in &guard.favorites {
                if !t.source.eq_ignore_ascii_case("local") {
                    keys.insert(format!("{}:{}", t.source, t.id));
                }
            }
            for pl in &guard.playlists {
                for t in &pl.tracks {
                    if !t.source.eq_ignore_ascii_case("local") {
                        keys.insert(format!("{}:{}", t.source, t.id));
                    }
                }
            }
        }
        keys
    }

    pub fn replace_library_track(
        &self,
        old_id: &str,
        old_source: &str,
        new_track: Track,
    ) -> Result<LibraryState, String> {
        let snapshot = {
            let mut guard = self.library.write().map_err(|e| e.to_string())?;
            replace_track_in_vec(&mut guard.favorites, old_id, old_source, &new_track);
            for pl in &mut guard.playlists {
                replace_track_in_vec(&mut pl.tracks, old_id, old_source, &new_track);
            }
            guard.clone()
        };
        self.persist_library(&snapshot)?;
        Ok(snapshot)
    }

    pub fn save_settings(&self, mut settings: AppSettings) -> Result<AppSettings, String> {
        if settings.download_dir.trim().is_empty() {
            settings.download_dir = self
                .base_dir
                .join("downloads")
                .to_string_lossy()
                .to_string();
        }
        settings.page_size = if settings.page_size == 0 {
            50
        } else {
            settings.page_size.clamp(10, 500)
        };
        let snapshot = {
            let mut guard = self.library.write().map_err(|e| e.to_string())?;
            guard.settings = settings.clone();
            guard.clone()
        };
        self.persist_library(&snapshot)?;
        Ok(settings)
    }

    pub fn toggle_favorite(&self, track: Track) -> Result<bool, String> {
        let (is_fav, snapshot) = {
            let mut guard = self.library.write().map_err(|e| e.to_string())?;
            if let Some(pos) = guard
                .favorites
                .iter()
                .position(|t| t.id == track.id && t.source == track.source)
            {
                guard.favorites.remove(pos);
                (false, guard.clone())
            } else {
                guard.favorites.insert(0, track);
                (true, guard.clone())
            }
        };
        self.persist_library(&snapshot)?;
        Ok(is_fav)
    }

    pub fn create_playlist(&self, name: String) -> Result<UserPlaylist, String> {
        self.create_playlist_with_meta(name, None, None, false, Vec::new())
    }

    pub fn create_playlist_with_meta(
        &self,
        name: String,
        description: Option<String>,
        cover_url: Option<String>,
        pinned: bool,
        tracks: Vec<Track>,
    ) -> Result<UserPlaylist, String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err("Playlist name cannot be empty".to_string());
        }
        let now = now_epoch_secs();
        let clean_cover = cover_url
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty());
        let mut seen = HashSet::new();
        let deduped_tracks: Vec<Track> = tracks
            .into_iter()
            .filter(|t| seen.insert(format!("{}:{}", t.source, t.id)))
            .collect();
        let playlist = UserPlaylist {
            id: uuid::Uuid::new_v4().to_string(),
            name: trimmed.to_string(),
            created_at: now,
            updated_at: now,
            description: description.unwrap_or_default().trim().to_string(),
            cover_url: clean_cover,
            pinned,
            tracks: deduped_tracks,
        };
        let snapshot = {
            let mut guard = self.library.write().map_err(|e| e.to_string())?;
            guard.playlists.push(playlist.clone());
            guard.clone()
        };
        self.persist_library(&snapshot)?;
        Ok(playlist)
    }

    pub fn delete_playlist(&self, playlist_id: &str) -> Result<bool, String> {
        let (removed, snapshot) = {
            let mut guard = self.library.write().map_err(|e| e.to_string())?;
            let before = guard.playlists.len();
            guard.playlists.retain(|p| p.id != playlist_id);
            (guard.playlists.len() != before, guard.clone())
        };
        if removed {
            self.persist_library(&snapshot)?;
        }
        Ok(removed)
    }

    pub fn add_to_playlist(&self, playlist_id: &str, track: Track) -> Result<UserPlaylist, String> {
        let (updated, snapshot) = {
            let mut guard = self.library.write().map_err(|e| e.to_string())?;
            let pl = guard
                .playlists
                .iter_mut()
                .find(|p| p.id == playlist_id)
                .ok_or_else(|| format!("Playlist not found: {playlist_id}"))?;
            if !pl
                .tracks
                .iter()
                .any(|t| t.id == track.id && t.source == track.source)
            {
                pl.tracks.push(track);
            }
            let updated = pl.clone();
            (updated, guard.clone())
        };
        self.persist_library(&snapshot)?;
        Ok(updated)
    }

    pub fn remove_from_playlist(
        &self,
        playlist_id: &str,
        track_id: &str,
        source: &str,
    ) -> Result<UserPlaylist, String> {
        let (updated, snapshot) = {
            let mut guard = self.library.write().map_err(|e| e.to_string())?;
            let pl = guard
                .playlists
                .iter_mut()
                .find(|p| p.id == playlist_id)
                .ok_or_else(|| format!("Playlist not found: {playlist_id}"))?;
            pl.tracks
                .retain(|t| !(t.id == track_id && (source.is_empty() || t.source == source)));
            let updated = pl.clone();
            (updated, guard.clone())
        };
        self.persist_library(&snapshot)?;
        Ok(updated)
    }

    pub fn summary(&self) -> LibrarySummary {
        let lib = self.get_library();
        let lx = self.list_lx_sources();
        LibrarySummary {
            favorites_count: lib.favorites.len(),
            playlists: lib
                .playlists
                .iter()
                .map(|p| PlaylistOverview {
                    id: p.id.clone(),
                    name: p.name.clone(),
                    created_at: p.created_at,
                    track_count: p.tracks.len(),
                })
                .collect(),
            history_count: lib.history.len(),
            local_folders: lib.settings.local_folders.clone(),
            active_lx_source_ids: lib.settings.effective_lx_source_ids(),
            lx_sources_count: lx.len(),
            data_dir: self.base_dir.to_string_lossy().to_string(),
        }
    }

    pub fn resolve_playlist(&self, id_or_name: &str) -> Result<UserPlaylist, String> {
        let guard = self.library.read().map_err(|e| e.to_string())?;
        let idx = find_playlist_index(&guard.playlists, id_or_name)?;
        Ok(guard.playlists[idx].clone())
    }

    pub fn rename_playlist(&self, id_or_name: &str, new_name: String) -> Result<UserPlaylist, String> {
        let trimmed = new_name.trim();
        if trimmed.is_empty() {
            return Err("Playlist name cannot be empty".to_string());
        }
        let (updated, snapshot) = {
            let mut guard = self.library.write().map_err(|e| e.to_string())?;
            let idx = find_playlist_index(&guard.playlists, id_or_name)?;
            guard.playlists[idx].name = trimmed.to_string();
            guard.playlists[idx].updated_at = now_epoch_secs();
            let updated = guard.playlists[idx].clone();
            (updated, guard.clone())
        };
        self.persist_library(&snapshot)?;
        Ok(updated)
    }

    pub fn update_playlist(
        &self,
        id_or_name: &str,
        name: String,
        description: Option<String>,
        cover_url: Option<String>,
        pinned: Option<bool>,
    ) -> Result<UserPlaylist, String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err("Playlist name cannot be empty".to_string());
        }
        let (updated, snapshot) = {
            let mut guard = self.library.write().map_err(|e| e.to_string())?;
            let idx = find_playlist_index(&guard.playlists, id_or_name)?;
            let pl = &mut guard.playlists[idx];
            pl.name = trimmed.to_string();
            if let Some(desc) = description {
                pl.description = desc.trim().to_string();
            }
            if let Some(cover) = cover_url {
                let c = cover.trim();
                pl.cover_url = if c.is_empty() {
                    None
                } else {
                    Some(c.to_string())
                };
            }
            if let Some(pin) = pinned {
                pl.pinned = pin;
            }
            pl.updated_at = now_epoch_secs();
            let updated = pl.clone();
            (updated, guard.clone())
        };
        self.persist_library(&snapshot)?;
        Ok(updated)
    }

    pub fn duplicate_playlist(
        &self,
        id_or_name: &str,
        new_name: Option<String>,
    ) -> Result<UserPlaylist, String> {
        let (duplicated, snapshot) = {
            let mut guard = self.library.write().map_err(|e| e.to_string())?;
            let idx = find_playlist_index(&guard.playlists, id_or_name)?;
            let src = guard.playlists[idx].clone();
            let target_name = new_name
                .map(|n| n.trim().to_string())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| format!("{} (副本)", src.name));
            let now = now_epoch_secs();
            let dup = UserPlaylist {
                id: uuid::Uuid::new_v4().to_string(),
                name: target_name,
                created_at: now,
                updated_at: now,
                description: src.description,
                cover_url: src.cover_url,
                pinned: false,
                tracks: src.tracks,
            };
            let insert_pos = (idx + 1).min(guard.playlists.len());
            guard.playlists.insert(insert_pos, dup.clone());
            (dup, guard.clone())
        };
        self.persist_library(&snapshot)?;
        Ok(duplicated)
    }

    pub fn reorder_playlists(&self, ordered_ids: Vec<String>) -> Result<Vec<UserPlaylist>, String> {
        let (result, snapshot) = {
            let mut guard = self.library.write().map_err(|e| e.to_string())?;
            let mut current = std::mem::take(&mut guard.playlists);
            let mut reordered = Vec::with_capacity(current.len());
            for id in &ordered_ids {
                if let Some(pos) = current.iter().position(|p| p.id == *id) {
                    reordered.push(current.remove(pos));
                }
            }
            reordered.extend(current);
            guard.playlists = reordered.clone();
            (reordered, guard.clone())
        };
        self.persist_library(&snapshot)?;
        Ok(result)
    }

    pub fn move_playlist_track(
        &self,
        id_or_name: &str,
        track_spec: &str,
        direction: &str,
    ) -> Result<UserPlaylist, String> {
        let dir = direction.trim().to_ascii_lowercase();
        let (updated, changed, snapshot) = {
            let mut guard = self.library.write().map_err(|e| e.to_string())?;
            let idx = find_playlist_index(&guard.playlists, id_or_name)?;
            let pl = &mut guard.playlists[idx];
            let pos = pl
                .tracks
                .iter()
                .position(|t| track_matches_ref(t, track_spec))
                .ok_or_else(|| format!("Track not found in playlist: {track_spec}"))?;
            let len = pl.tracks.len();
            let new_pos = match dir.as_str() {
                "top" | "first" => 0,
                "up" | "prev" => pos.saturating_sub(1),
                "down" | "next" => (pos + 1).min(len.saturating_sub(1)),
                "bottom" | "last" => len.saturating_sub(1),
                _ => return Err(format!("Unsupported move direction: {direction}")),
            };
            let changed = new_pos != pos;
            if changed {
                let item = pl.tracks.remove(pos);
                pl.tracks.insert(new_pos, item);
                pl.updated_at = now_epoch_secs();
            }
            (pl.clone(), changed, guard.clone())
        };
        if changed {
            self.persist_library(&snapshot)?;
        }
        Ok(updated)
    }

    pub fn delete_playlist_by_ref(&self, id_or_name: &str) -> Result<UserPlaylist, String> {
        let (removed, snapshot) = {
            let mut guard = self.library.write().map_err(|e| e.to_string())?;
            let idx = find_playlist_index(&guard.playlists, id_or_name)?;
            let removed = guard.playlists.remove(idx);
            (removed, guard.clone())
        };
        self.persist_library(&snapshot)?;
        Ok(removed)
    }

    pub fn add_tracks_to_playlist(
        &self,
        id_or_name: &str,
        tracks: Vec<Track>,
    ) -> Result<(UserPlaylist, usize, usize), String> {
        let (updated, added, skipped, snapshot) = {
            let mut guard = self.library.write().map_err(|e| e.to_string())?;
            let idx = find_playlist_index(&guard.playlists, id_or_name)?;
            let pl = &mut guard.playlists[idx];
            let mut added = 0usize;
            let mut skipped = 0usize;
            for track in tracks {
                if pl
                    .tracks
                    .iter()
                    .any(|t| t.id == track.id && t.source == track.source)
                {
                    skipped += 1;
                } else {
                    pl.tracks.push(track);
                    added += 1;
                }
            }
            let updated = pl.clone();
            (updated, added, skipped, guard.clone())
        };
        if added > 0 {
            self.persist_library(&snapshot)?;
        }
        Ok((updated, added, skipped))
    }

    pub fn remove_tracks_from_playlist(
        &self,
        id_or_name: &str,
        keys_or_ids: &[String],
    ) -> Result<(UserPlaylist, usize), String> {
        if keys_or_ids.is_empty() {
            let pl = self.resolve_playlist(id_or_name)?;
            return Ok((pl, 0));
        }
        let (updated, removed, snapshot) = {
            let mut guard = self.library.write().map_err(|e| e.to_string())?;
            let idx = find_playlist_index(&guard.playlists, id_or_name)?;
            let pl = &mut guard.playlists[idx];
            let before = pl.tracks.len();
            pl.tracks
                .retain(|t| !keys_or_ids.iter().any(|spec| track_matches_ref(t, spec)));
            let removed = before.saturating_sub(pl.tracks.len());
            let updated = pl.clone();
            (updated, removed, guard.clone())
        };
        if removed > 0 {
            self.persist_library(&snapshot)?;
        }
        Ok((updated, removed))
    }

    pub fn clear_playlist(&self, id_or_name: &str) -> Result<UserPlaylist, String> {
        let (updated, changed, snapshot) = {
            let mut guard = self.library.write().map_err(|e| e.to_string())?;
            let idx = find_playlist_index(&guard.playlists, id_or_name)?;
            let changed = !guard.playlists[idx].tracks.is_empty();
            guard.playlists[idx].tracks.clear();
            let updated = guard.playlists[idx].clone();
            (updated, changed, guard.clone())
        };
        if changed {
            self.persist_library(&snapshot)?;
        }
        Ok(updated)
    }

    pub fn dedup_playlist(&self, id_or_name: &str) -> Result<(UserPlaylist, usize), String> {
        let (updated, removed, snapshot) = {
            let mut guard = self.library.write().map_err(|e| e.to_string())?;
            let idx = find_playlist_index(&guard.playlists, id_or_name)?;
            let pl = &mut guard.playlists[idx];
            let before = pl.tracks.len();
            let mut seen = HashSet::new();
            pl.tracks
                .retain(|t| seen.insert(format!("{}:{}", t.source, t.id)));
            let removed = before.saturating_sub(pl.tracks.len());
            let updated = pl.clone();
            (updated, removed, guard.clone())
        };
        if removed > 0 {
            self.persist_library(&snapshot)?;
        }
        Ok((updated, removed))
    }

    pub fn sort_playlist(
        &self,
        id_or_name: &str,
        sort_by: &str,
        descending: bool,
    ) -> Result<UserPlaylist, String> {
        let mode = sort_by.trim().to_ascii_lowercase();
        if !matches!(
            mode.as_str(),
            "name" | "title" | "artist" | "album" | "duration" | "source" | "reverse"
        ) {
            return Err(format!(
                "Unsupported sort field '{sort_by}' (use name, artist, album, duration, source, or reverse)"
            ));
        }
        let (updated, snapshot) = {
            let mut guard = self.library.write().map_err(|e| e.to_string())?;
            let idx = find_playlist_index(&guard.playlists, id_or_name)?;
            let pl = &mut guard.playlists[idx];
            if mode == "reverse" {
                pl.tracks.reverse();
            } else {
                pl.tracks.sort_by(|a, b| {
                    let ord = match mode.as_str() {
                        "artist" => a
                            .artist
                            .to_lowercase()
                            .cmp(&b.artist.to_lowercase())
                            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
                        "album" => a
                            .album
                            .to_lowercase()
                            .cmp(&b.album.to_lowercase())
                            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
                        "duration" => a
                            .duration_ms
                            .cmp(&b.duration_ms)
                            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
                        "source" => a
                            .source
                            .to_lowercase()
                            .cmp(&b.source.to_lowercase())
                            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
                        _ => a
                            .name
                            .to_lowercase()
                            .cmp(&b.name.to_lowercase())
                            .then_with(|| a.artist.to_lowercase().cmp(&b.artist.to_lowercase())),
                    };
                    if descending {
                        ord.reverse()
                    } else {
                        ord
                    }
                });
            }
            pl.updated_at = now_epoch_secs();
            let updated = pl.clone();
            (updated, guard.clone())
        };
        self.persist_library(&snapshot)?;
        Ok(updated)
    }

    pub fn add_favorites(&self, tracks: Vec<Track>) -> Result<(usize, usize, usize), String> {
        let (added, skipped, total, snapshot) = {
            let mut guard = self.library.write().map_err(|e| e.to_string())?;
            let mut added = 0usize;
            let mut skipped = 0usize;
            // Preserve input order at the front while deduplicating
            let mut to_insert = Vec::new();
            for track in tracks {
                let dup_existing = guard
                    .favorites
                    .iter()
                    .any(|t| t.id == track.id && t.source == track.source);
                let dup_pending = to_insert
                    .iter()
                    .any(|t: &Track| t.id == track.id && t.source == track.source);
                if dup_existing || dup_pending {
                    skipped += 1;
                } else {
                    to_insert.push(track);
                    added += 1;
                }
            }
            for t in to_insert.into_iter().rev() {
                guard.favorites.insert(0, t);
            }
            let total = guard.favorites.len();
            (added, skipped, total, guard.clone())
        };
        if added > 0 {
            self.persist_library(&snapshot)?;
        }
        Ok((added, skipped, total))
    }

    pub fn remove_favorites(&self, keys_or_ids: &[String]) -> Result<(usize, usize), String> {
        if keys_or_ids.is_empty() {
            let total = self.get_library().favorites.len();
            return Ok((0, total));
        }
        let (removed, total, snapshot) = {
            let mut guard = self.library.write().map_err(|e| e.to_string())?;
            let before = guard.favorites.len();
            guard
                .favorites
                .retain(|t| !keys_or_ids.iter().any(|spec| track_matches_ref(t, spec)));
            let removed = before.saturating_sub(guard.favorites.len());
            let total = guard.favorites.len();
            (removed, total, guard.clone())
        };
        if removed > 0 {
            self.persist_library(&snapshot)?;
        }
        Ok((removed, total))
    }

    pub fn copy_or_move_tracks(
        &self,
        from: &str,
        to: &str,
        keys_or_ids: &[String],
        move_tracks: bool,
        all: bool,
    ) -> Result<CopyMoveResult, String> {
        if !all && keys_or_ids.is_empty() {
            return Err("Specify --track keys/ids or --all".to_string());
        }
        enum CollectionTarget {
            Favorites,
            History,
            Playlist(usize),
        }

        let (result, changed, snapshot) = {
            let mut guard = self.library.write().map_err(|e| e.to_string())?;

            let resolve_collection = |spec: &str, pls: &[UserPlaylist]| -> Result<CollectionTarget, String> {
                match spec.trim().to_ascii_lowercase().as_str() {
                    "favorites" | "fav" | "liked" => Ok(CollectionTarget::Favorites),
                    "history" | "recent" => Ok(CollectionTarget::History),
                    _ => Ok(CollectionTarget::Playlist(find_playlist_index(pls, spec)?)),
                }
            };

            let src = resolve_collection(from, &guard.playlists)?;
            let dst = resolve_collection(to, &guard.playlists)?;

            if matches!(dst, CollectionTarget::History) {
                return Err("Cannot copy or move tracks into 'history'".to_string());
            }

            let same_target = match (&src, &dst) {
                (CollectionTarget::Favorites, CollectionTarget::Favorites) => true,
                (CollectionTarget::Playlist(a), CollectionTarget::Playlist(b)) => a == b,
                _ => false,
            };
            if same_target {
                return Err("Source and destination collections are the same".to_string());
            }

            let src_label = match &src {
                CollectionTarget::Favorites => "favorites".to_string(),
                CollectionTarget::History => "history".to_string(),
                CollectionTarget::Playlist(i) => guard.playlists[*i].name.clone(),
            };
            let dst_label = match &dst {
                CollectionTarget::Favorites => "favorites".to_string(),
                CollectionTarget::History => "history".to_string(),
                CollectionTarget::Playlist(i) => guard.playlists[*i].name.clone(),
            };

            let selected: Vec<Track> = {
                let src_slice: &[Track] = match &src {
                    CollectionTarget::Favorites => &guard.favorites,
                    CollectionTarget::History => &guard.history,
                    CollectionTarget::Playlist(i) => &guard.playlists[*i].tracks,
                };
                if all {
                    src_slice.to_vec()
                } else {
                    src_slice
                        .iter()
                        .filter(|t| keys_or_ids.iter().any(|spec| track_matches_ref(t, spec)))
                        .cloned()
                        .collect()
                }
            };

            let mut copied = 0usize;
            let mut skipped = 0usize;
            let to_total = match &dst {
                CollectionTarget::Favorites => {
                    let mut to_insert = Vec::new();
                    for t in &selected {
                        let dup = guard
                            .favorites
                            .iter()
                            .any(|e| e.id == t.id && e.source == t.source)
                            || to_insert
                                .iter()
                                .any(|e: &Track| e.id == t.id && e.source == t.source);
                        if dup {
                            skipped += 1;
                        } else {
                            to_insert.push(t.clone());
                            copied += 1;
                        }
                    }
                    for t in to_insert.into_iter().rev() {
                        guard.favorites.insert(0, t);
                    }
                    guard.favorites.len()
                }
                CollectionTarget::Playlist(dst_idx) => {
                    let dst_pl = &mut guard.playlists[*dst_idx];
                    for t in &selected {
                        if dst_pl
                            .tracks
                            .iter()
                            .any(|e| e.id == t.id && e.source == t.source)
                        {
                            skipped += 1;
                        } else {
                            dst_pl.tracks.push(t.clone());
                            copied += 1;
                        }
                    }
                    dst_pl.tracks.len()
                }
                CollectionTarget::History => unreachable!(),
            };

            let mut removed_from_source = 0usize;
            if move_tracks && !selected.is_empty() {
                let selected_keys: HashSet<String> =
                    selected.iter().map(|t| format!("{}:{}", t.source, t.id)).collect();
                match &src {
                    CollectionTarget::Favorites => {
                        let before = guard.favorites.len();
                        guard
                            .favorites
                            .retain(|t| !selected_keys.contains(&format!("{}:{}", t.source, t.id)));
                        removed_from_source = before.saturating_sub(guard.favorites.len());
                    }
                    CollectionTarget::History => {
                        let before = guard.history.len();
                        guard
                            .history
                            .retain(|t| !selected_keys.contains(&format!("{}:{}", t.source, t.id)));
                        removed_from_source = before.saturating_sub(guard.history.len());
                    }
                    CollectionTarget::Playlist(src_idx) => {
                        let pl = &mut guard.playlists[*src_idx];
                        let before = pl.tracks.len();
                        pl.tracks
                            .retain(|t| !selected_keys.contains(&format!("{}:{}", t.source, t.id)));
                        removed_from_source = before.saturating_sub(pl.tracks.len());
                    }
                }
            }

            let changed = copied > 0 || removed_from_source > 0;
            let res = CopyMoveResult {
                from: src_label,
                to: dst_label,
                moved: move_tracks,
                copied,
                skipped,
                removed_from_source,
                to_total,
            };
            (res, changed, guard.clone())
        };

        if changed {
            self.persist_library(&snapshot)?;
        }
        Ok(result)
    }

    pub fn find_tracks_in_library(&self, query: &str, scope: &str) -> Vec<LibraryTrackMatch> {
        let q = query.trim().to_ascii_lowercase();
        let scope_lower = scope.trim().to_ascii_lowercase();
        let lib = self.get_library();
        let mut out = Vec::new();

        let matches_query = |t: &Track| -> bool {
            if q.is_empty() {
                return true;
            }
            let key = format!("{}:{}", t.source, t.id).to_ascii_lowercase();
            t.name.to_ascii_lowercase().contains(&q)
                || t.artist.to_ascii_lowercase().contains(&q)
                || t.album.to_ascii_lowercase().contains(&q)
                || key.contains(&q)
        };

        if matches!(scope_lower.as_str(), "" | "all" | "favorites" | "fav") {
            for t in &lib.favorites {
                if matches_query(t) {
                    out.push(LibraryTrackMatch {
                        location: "favorites".to_string(),
                        playlist_id: None,
                        playlist_name: None,
                        track: t.clone(),
                    });
                }
            }
        }

        if matches!(scope_lower.as_str(), "" | "all" | "playlists" | "playlist") {
            for pl in &lib.playlists {
                for t in &pl.tracks {
                    if matches_query(t) {
                        out.push(LibraryTrackMatch {
                            location: "playlist".to_string(),
                            playlist_id: Some(pl.id.clone()),
                            playlist_name: Some(pl.name.clone()),
                            track: t.clone(),
                        });
                    }
                }
            }
        }

        if matches!(scope_lower.as_str(), "" | "all" | "history" | "recent") {
            for t in &lib.history {
                if matches_query(t) {
                    out.push(LibraryTrackMatch {
                        location: "history".to_string(),
                        playlist_id: None,
                        playlist_name: None,
                        track: t.clone(),
                    });
                }
            }
        }

        out
    }

    pub fn resolve_track_by_ref(&self, spec: &str, local_tracks: &[Track]) -> Option<Track> {
        let lib = self.get_library();
        if let Some(t) = lib.favorites.iter().find(|t| track_matches_ref(t, spec)) {
            return Some(t.clone());
        }
        for pl in &lib.playlists {
            if let Some(t) = pl.tracks.iter().find(|t| track_matches_ref(t, spec)) {
                return Some(t.clone());
            }
        }
        if let Some(t) = lib.history.iter().find(|t| track_matches_ref(t, spec)) {
            return Some(t.clone());
        }
        local_tracks
            .iter()
            .find(|t| track_matches_ref(t, spec))
            .cloned()
    }

    pub fn record_history(&self, track: Track) -> Result<(), String> {
        const MAX_HISTORY: usize = 200;
        let snapshot = {
            let mut guard = self.library.write().map_err(|e| e.to_string())?;
            guard
                .history
                .retain(|t| !(t.id == track.id && t.source == track.source));
            guard.history.insert(0, track);
            if guard.history.len() > MAX_HISTORY {
                guard.history.truncate(MAX_HISTORY);
            }
            guard.clone()
        };
        self.persist_library(&snapshot)
    }

    pub fn clear_history(&self) -> Result<(), String> {
        let snapshot = {
            let mut guard = self.library.write().map_err(|e| e.to_string())?;
            guard.history.clear();
            guard.clone()
        };
        self.persist_library(&snapshot)
    }

    pub fn add_local_folder(&self, folder: &str) -> Result<AppSettings, String> {
        let (settings, snapshot) = {
            let mut guard = self.library.write().map_err(|e| e.to_string())?;
            if !guard
                .settings
                .local_folders
                .iter()
                .any(|f| f.eq_ignore_ascii_case(folder))
            {
                guard.settings.local_folders.push(folder.to_string());
            }
            (guard.settings.clone(), guard.clone())
        };
        self.persist_library(&snapshot)?;
        Ok(settings)
    }

    pub fn remove_local_folder(&self, folder: &str) -> Result<AppSettings, String> {
        let (settings, snapshot) = {
            let mut guard = self.library.write().map_err(|e| e.to_string())?;
            guard
                .settings
                .local_folders
                .retain(|f| !f.eq_ignore_ascii_case(folder));
            (guard.settings.clone(), guard.clone())
        };
        self.persist_library(&snapshot)?;
        Ok(settings)
    }

    pub fn list_downloads(&self) -> Vec<DownloadRecord> {
        self.downloads
            .read()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    /// 查找某首歌（按 `source:id`）已有的下载记录，用于重复下载时复用同一文件而不是再存一份。
    pub fn find_download_by_track(&self, track: &Track) -> Option<DownloadRecord> {
        let key = format!("{}:{}", track.source, track.id);
        self.downloads
            .read()
            .ok()?
            .iter()
            .find(|d| format!("{}:{}", d.track.source, d.track.id) == key)
            .cloned()
    }

    pub fn record_download(&self, record: DownloadRecord) -> Result<DownloadRecord, String> {
        let snapshot = {
            let mut guard = self.downloads.write().map_err(|e| e.to_string())?;
            let track_key = format!("{}:{}", record.track.source, record.track.id);
            let display_key = download_display_key(&record.track);
            // 同一文件、同一曲目、或同一「歌手 - 歌名」只保留最新一条，避免重复下载产生反复出现的重复项。
            guard.retain(|d| {
                d.file_path != record.file_path
                    && format!("{}:{}", d.track.source, d.track.id) != track_key
                    && download_display_key(&d.track) != display_key
            });
            guard.insert(0, record.clone());
            guard.clone()
        };
        self.persist_downloads(&snapshot)?;
        Ok(record)
    }

    /* ---- Play Statistics ---- */

    pub fn play_stats(&self) -> Vec<TrackPlayStat> {
        let mut list = self
            .play_stats
            .read()
            .map(|g| g.tracks.clone())
            .unwrap_or_default();
        sort_play_stats(&mut list);
        list
    }

    pub fn record_play(&self, track: &Track, played_ms: u64) -> Result<TrackPlayStat, String> {
        let snapshot = {
            let mut guard = self.play_stats.write().map_err(|e| e.to_string())?;
            let key = format!("{}:{}", track.source, track.id);
            let now = now_epoch_secs();
            let entry = if let Some(pos) = guard
                .tracks
                .iter()
                .position(|s| format!("{}:{}", s.track.source, s.track.id) == key)
            {
                let mut entry = guard.tracks.remove(pos);
                // 刷新曲目快照，保证封面 / 歌名等信息是最新的
                entry.track = track.clone();
                entry.play_count = entry.play_count.saturating_add(1);
                entry.total_played_ms = entry.total_played_ms.saturating_add(played_ms);
                entry.last_played_at = now;
                entry
            } else {
                TrackPlayStat {
                    track: track.clone(),
                    play_count: 1,
                    last_played_at: now,
                    total_played_ms: played_ms,
                }
            };
            let result = entry.clone();
            guard.tracks.push(entry);
            // 限制统计条目上限，避免长期使用后文件无限膨胀
            const MAX_STATS: usize = 5000;
            if guard.tracks.len() > MAX_STATS {
                sort_play_stats(&mut guard.tracks);
                guard.tracks.truncate(MAX_STATS);
            }
            guard.updated_at = now;
            (guard.clone(), result)
        };
        self.persist_play_stats(&snapshot.0)?;
        Ok(snapshot.1)
    }

    pub fn clear_play_stats(&self) -> Result<(), String> {
        let snapshot = {
            let mut guard = self.play_stats.write().map_err(|e| e.to_string())?;
            guard.tracks.clear();
            guard.updated_at = now_epoch_secs();
            guard.clone()
        };
        self.persist_play_stats(&snapshot)
    }

    pub fn list_lx_sources(&self) -> Vec<LxSourceMeta> {
        self.lx_sources
            .read()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn import_lx_source(
        &self,
        script_text: &str,
        origin_url: Option<String>,
    ) -> Result<LxSourceMeta, String> {
        if script_text.trim().is_empty() {
            return Err("LX source script cannot be empty".to_string());
        }
        let header = parse_lx_header(script_text);
        let id = uuid::Uuid::new_v4().to_string();
        let meta = LxSourceMeta {
            id: id.clone(),
            name: if header.name.is_empty() {
                "Custom LX Source".to_string()
            } else {
                header.name
            },
            version: if header.version.is_empty() {
                "1.0.0".to_string()
            } else {
                header.version
            },
            author: header.author,
            description: header.description,
            homepage: header.homepage,
            origin_url,
            enabled: true,
            created_at: now_epoch_secs(),
        };

        let script_path = self.lx_sources_dir().join(format!("{id}.js"));
        atomic_write_bytes(&script_path, script_text.as_bytes())?;

        let snapshot = {
            let mut guard = self.lx_sources.write().map_err(|e| e.to_string())?;
            guard.push(meta.clone());
            guard.clone()
        };
        self.persist_lx_sources(&snapshot)?;

        Ok(meta)
    }

    pub fn remove_lx_source(&self, id: &str) -> Result<bool, String> {
        let (removed, snapshot) = {
            let mut guard = self.lx_sources.write().map_err(|e| e.to_string())?;
            let before = guard.len();
            guard.retain(|s| s.id != id);
            (guard.len() != before, guard.clone())
        };
        if removed {
            let script_path = self.lx_sources_dir().join(format!("{id}.js"));
            let _ = fs::remove_file(script_path);
            self.persist_lx_sources(&snapshot)?;

            // Clear active_lx_source_id / active_lx_source_ids if they pointed to the removed source
            let mut cleared_lib = None;
            {
                let mut lib_guard = self.library.write().map_err(|e| e.to_string())?;
                let mut changed = false;
                if let Some(ref mut ids) = lib_guard.settings.active_lx_source_ids {
                    let before_len = ids.len();
                    ids.retain(|x| x != id);
                    if ids.len() != before_len {
                        changed = true;
                    }
                    let next_primary = ids.first().cloned();
                    if lib_guard.settings.active_lx_source_id != next_primary {
                        lib_guard.settings.active_lx_source_id = next_primary;
                        changed = true;
                    }
                } else if lib_guard.settings.active_lx_source_id.as_deref() == Some(id) {
                    lib_guard.settings.active_lx_source_id = None;
                    changed = true;
                }
                if changed {
                    cleared_lib = Some(lib_guard.clone());
                }
            }
            if let Some(lib) = cleared_lib {
                self.persist_library(&lib)?;
            }
        }
        Ok(removed)
    }

    pub fn set_active_lx_source(&self, id: Option<String>) -> Result<Option<String>, String> {
        let ids: Vec<String> = id.clone().into_iter().collect();
        self.set_active_lx_sources(ids)?;
        Ok(id)
    }

    pub fn set_active_lx_sources(&self, ids: Vec<String>) -> Result<Vec<String>, String> {
        let valid_ids: Vec<String> = {
            let sources_guard = self.lx_sources.read().map_err(|e| e.to_string())?;
            let mut out = Vec::new();
            for raw in ids {
                if !sources_guard.iter().any(|s| s.id == raw) {
                    return Err(format!("LX source not found: {raw}"));
                }
                if !out.contains(&raw) {
                    out.push(raw);
                }
            }
            out
        };

        let lx_snapshot = {
            let mut sources_guard = self.lx_sources.write().map_err(|e| e.to_string())?;
            for src in sources_guard.iter_mut() {
                src.enabled = valid_ids.contains(&src.id);
            }
            sources_guard.clone()
        };
        self.persist_lx_sources(&lx_snapshot)?;

        let lib_snapshot = {
            let mut guard = self.library.write().map_err(|e| e.to_string())?;
            guard.settings.active_lx_source_ids = Some(valid_ids.clone());
            guard.settings.active_lx_source_id = valid_ids.first().cloned();
            guard.clone()
        };
        self.persist_library(&lib_snapshot)?;
        Ok(valid_ids)
    }

    pub fn reorder_lx_sources(&self, ordered_ids: Vec<String>) -> Result<Vec<LxSourceMeta>, String> {
        let lx_snapshot = {
            let mut guard = self.lx_sources.write().map_err(|e| e.to_string())?;
            let mut reordered = Vec::with_capacity(guard.len());
            for id in &ordered_ids {
                if let Some(pos) = guard.iter().position(|s| &s.id == id) {
                    reordered.push(guard.remove(pos));
                }
            }
            reordered.append(&mut *guard);
            *guard = reordered;
            guard.clone()
        };
        self.persist_lx_sources(&lx_snapshot)?;

        // Align active_lx_source_ids order with the new source priority order
        let lib_snapshot = {
            let mut lib_guard = self.library.write().map_err(|e| e.to_string())?;
            let current_active = lib_guard.settings.effective_lx_source_ids();
            let aligned: Vec<String> = lx_snapshot
                .iter()
                .filter(|s| current_active.contains(&s.id))
                .map(|s| s.id.clone())
                .collect();
            if lib_guard.settings.active_lx_source_ids.is_some() || !aligned.is_empty() {
                lib_guard.settings.active_lx_source_ids = Some(aligned.clone());
                lib_guard.settings.active_lx_source_id = aligned.first().cloned();
            }
            lib_guard.clone()
        };
        self.persist_library(&lib_snapshot)?;

        Ok(lx_snapshot)
    }

    pub fn set_primary_lx_source(&self, id: &str) -> Result<Vec<LxSourceMeta>, String> {
        let mut lx_snapshot = {
            let mut guard = self.lx_sources.write().map_err(|e| e.to_string())?;
            let pos = guard
                .iter()
                .position(|s| s.id == id)
                .ok_or_else(|| format!("LX source not found: {id}"))?;
            let mut target = guard.remove(pos);
            target.enabled = true;
            guard.insert(0, target);
            guard.clone()
        };

        let lib_snapshot = {
            let mut lib_guard = self.library.write().map_err(|e| e.to_string())?;
            let current_active = lib_guard.settings.effective_lx_source_ids();
            let mut next_active = Vec::with_capacity(current_active.len() + 1);
            next_active.push(id.to_string());
            for src in &lx_snapshot {
                if src.id != id && current_active.contains(&src.id) {
                    next_active.push(src.id.clone());
                }
            }
            lib_guard.settings.active_lx_source_ids = Some(next_active.clone());
            lib_guard.settings.active_lx_source_id = Some(id.to_string());
            for src in lx_snapshot.iter_mut() {
                src.enabled = next_active.contains(&src.id);
            }
            lib_guard.clone()
        };

        {
            let mut guard = self.lx_sources.write().map_err(|e| e.to_string())?;
            *guard = lx_snapshot.clone();
        }
        self.persist_lx_sources(&lx_snapshot)?;
        self.persist_library(&lib_snapshot)?;
        Ok(lx_snapshot)
    }

    pub fn get_lx_source_script(&self, id: &str) -> Result<String, String> {
        validate_lx_source_id(id)?;
        let script_path = self.lx_sources_dir().join(format!("{id}.js"));
        fs::read_to_string(&script_path)
            .map_err(|e| format!("Failed to read LX source script {id}: {e}"))
    }

    pub(crate) fn write_lx_source_script(&self, id: &str, script: &str) -> Result<(), String> {
        validate_lx_source_id(id)?;
        let script_path = self.lx_sources_dir().join(format!("{id}.js"));
        atomic_write_bytes(&script_path, script.as_bytes())
    }

    pub(crate) fn remove_lx_source_script(&self, id: &str) {
        if validate_lx_source_id(id).is_ok() {
            let script_path = self.lx_sources_dir().join(format!("{id}.js"));
            let _ = fs::remove_file(script_path);
        }
    }

    pub(crate) fn update_library_with<F>(&self, mutator: F) -> Result<LibraryState, String>
    where
        F: FnOnce(&mut LibraryState),
    {
        let snapshot = {
            let mut guard = self.library.write().map_err(|e| e.to_string())?;
            mutator(&mut guard);
            if guard.settings.download_dir.trim().is_empty() {
                guard.settings.download_dir = self
                    .base_dir
                    .join("downloads")
                    .to_string_lossy()
                    .to_string();
            }
            guard.clone()
        };
        self.persist_library(&snapshot)?;
        Ok(snapshot)
    }

    pub(crate) fn update_lx_sources_with<F>(&self, mutator: F) -> Result<Vec<LxSourceMeta>, String>
    where
        F: FnOnce(&mut Vec<LxSourceMeta>),
    {
        let snapshot = {
            let mut guard = self.lx_sources.write().map_err(|e| e.to_string())?;
            mutator(&mut guard);
            guard.clone()
        };
        self.persist_lx_sources(&snapshot)?;
        Ok(snapshot)
    }

    fn persist_library(&self, state: &LibraryState) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(state).map_err(|e| e.to_string())?;
        atomic_write_bytes(&self.base_dir.join("library.json"), &bytes)
    }

    fn persist_downloads(&self, records: &[DownloadRecord]) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(records).map_err(|e| e.to_string())?;
        atomic_write_bytes(&self.base_dir.join("downloads.json"), &bytes)
    }

    fn persist_play_stats(&self, stats: &PlayStats) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(stats).map_err(|e| e.to_string())?;
        atomic_write_bytes(&self.base_dir.join("stats.json"), &bytes)
    }

    fn persist_lx_sources(&self, sources: &[LxSourceMeta]) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(sources).map_err(|e| e.to_string())?;
        atomic_write_bytes(&self.lx_sources_dir().join("index.json"), &bytes)
    }
}

/// 「歌手 - 歌名」归一化键：用于下载列表按歌曲去重（忽略大小写与首尾空白）。
fn download_display_key(track: &Track) -> String {
    format!(
        "{}|{}",
        track.artist.trim().to_lowercase(),
        track.name.trim().to_lowercase()
    )
}

/// 清洗历史下载记录：按下载时间倒序，保留每个文件 / 曲目 / 歌曲名的最新一条。
/// 返回清洗后的列表以及是否发生了变更。
fn dedupe_downloads(records: Vec<DownloadRecord>) -> (Vec<DownloadRecord>, bool) {
    let before = records.len();
    let mut sorted = records;
    sorted.sort_by(|a, b| b.downloaded_at.cmp(&a.downloaded_at).then_with(|| b.id.cmp(&a.id)));

    let mut seen_paths = HashSet::new();
    let mut seen_tracks = HashSet::new();
    let mut seen_names = HashSet::new();
    let mut out = Vec::with_capacity(sorted.len());
    for rec in sorted {
        let path_key = rec.file_path.trim().to_lowercase();
        let track_key = format!("{}:{}", rec.track.source, rec.track.id);
        let name_key = download_display_key(&rec.track);
        if !seen_paths.insert(path_key) {
            continue;
        }
        if !seen_tracks.insert(track_key) {
            continue;
        }
        if !seen_names.insert(name_key) {
            continue;
        }
        out.push(rec);
    }
    let changed = out.len() != before;
    (out, changed)
}

fn sort_play_stats(list: &mut [TrackPlayStat]) {
    list.sort_by(|a, b| {
        b.play_count
            .cmp(&a.play_count)
            .then_with(|| b.last_played_at.cmp(&a.last_played_at))
            .then_with(|| a.track.name.cmp(&b.track.name))
    });
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct ParsedLxHeader {
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub homepage: String,
}

pub fn parse_lx_header(script: &str) -> ParsedLxHeader {
    let mut header = ParsedLxHeader::default();
    let lines = script.lines().take(80);
    for raw_line in lines {
        let line = raw_line
            .trim()
            .trim_start_matches("/**")
            .trim_start_matches("/*")
            .trim_start_matches('*')
            .trim_start_matches("//")
            .trim_end_matches("*/")
            .trim();

        if let Some(rest) = line.strip_prefix("@name") {
            if let Some(val) = extract_tag_value(rest) {
                header.name = val;
            }
        } else if let Some(rest) = line.strip_prefix("@version") {
            if let Some(val) = extract_tag_value(rest) {
                header.version = val;
            }
        } else if let Some(rest) = line.strip_prefix("@author") {
            if let Some(val) = extract_tag_value(rest) {
                header.author = val;
            }
        } else if let Some(rest) = line.strip_prefix("@description") {
            if let Some(val) = extract_tag_value(rest) {
                header.description = val;
            }
        } else if let Some(rest) = line.strip_prefix("@homepage") {
            if let Some(val) = extract_tag_value(rest) {
                header.homepage = val;
            }
        }
    }
    header
}

fn extract_tag_value(rest: &str) -> Option<String> {
    if !rest.is_empty() && !rest.starts_with(char::is_whitespace) && !rest.starts_with(':') {
        return None;
    }
    let trimmed = rest.trim().trim_start_matches(':').trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn read_json_or_default<T>(path: &Path) -> Result<T, String>
where
    T: serde::de::DeserializeOwned + Default,
{
    if !path.exists() {
        return Ok(T::default());
    }
    let content = fs::read_to_string(path)
        .map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
    if content.trim().is_empty() {
        return Ok(T::default());
    }
    serde_json::from_str(&content)
        .map_err(|e| format!("Failed to parse {}: {e}", path.display()))
}

pub(crate) fn validate_lx_source_id(id: &str) -> Result<(), String> {
    if id.trim().is_empty() || id.contains('/') || id.contains('\\') || id.contains("..") {
        return Err("Invalid LX source id".to_string());
    }
    Ok(())
}

pub(crate) fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create dir {}: {e}", parent.display()))?;
    }
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("data.json");
    let tmp_path = path.with_file_name(format!("{file_name}.tmp.{}", uuid::Uuid::new_v4()));
    fs::write(&tmp_path, bytes)
        .map_err(|e| format!("Failed to write temp file {}: {e}", tmp_path.display()))?;
    if let Err(e) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Failed to rename {} to {}: {e}", tmp_path.display(), path.display()));
    }
    Ok(())
}

fn replace_track_in_vec(list: &mut Vec<Track>, old_id: &str, old_source: &str, new_track: &Track) {
    let same_target = old_id == new_track.id && old_source == new_track.source;
    let new_already_exists = !same_target
        && list
            .iter()
            .any(|t| t.id == new_track.id && t.source == new_track.source);

    let mut replaced = false;
    let mut idx = 0;
    while idx < list.len() {
        if list[idx].id == old_id && list[idx].source == old_source {
            if new_already_exists || replaced {
                list.remove(idx);
            } else {
                list[idx] = new_track.clone();
                replaced = true;
                idx += 1;
            }
        } else {
            idx += 1;
        }
    }
}

pub fn find_playlist_index(playlists: &[UserPlaylist], id_or_name: &str) -> Result<usize, String> {
    let query = id_or_name.trim();
    if query.is_empty() {
        return Err("Playlist identifier or name cannot be empty".to_string());
    }
    if let Some(pos) = playlists.iter().position(|p| p.id == query) {
        return Ok(pos);
    }
    let exact: Vec<usize> = playlists
        .iter()
        .enumerate()
        .filter(|(_, p)| p.name.trim() == query)
        .map(|(i, _)| i)
        .collect();
    if exact.len() == 1 {
        return Ok(exact[0]);
    }
    if exact.len() > 1 {
        let ids: Vec<String> = exact
            .iter()
            .map(|&i| format!("{} ({})", playlists[i].name, playlists[i].id))
            .collect();
        return Err(format!(
            "Ambiguous playlist name '{query}'; use ID instead: {}",
            ids.join(", ")
        ));
    }
    let ci: Vec<usize> = playlists
        .iter()
        .enumerate()
        .filter(|(_, p)| p.name.trim().eq_ignore_ascii_case(query))
        .map(|(i, _)| i)
        .collect();
    if ci.len() == 1 {
        return Ok(ci[0]);
    }
    if ci.len() > 1 {
        let ids: Vec<String> = ci
            .iter()
            .map(|&i| format!("{} ({})", playlists[i].name, playlists[i].id))
            .collect();
        return Err(format!(
            "Ambiguous playlist name '{query}'; use ID instead: {}",
            ids.join(", ")
        ));
    }
    Err(format!("Playlist not found: {query}"))
}

pub fn track_matches_ref(track: &Track, spec: &str) -> bool {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return false;
    }
    let full_key = format!("{}:{}", track.source, track.id);
    if full_key.eq_ignore_ascii_case(trimmed) || track.id == trimmed {
        return true;
    }
    if let Some((src, id)) = trimmed.split_once(':') {
        return track.source.eq_ignore_ascii_case(src.trim()) && track.id == id.trim();
    }
    false
}
