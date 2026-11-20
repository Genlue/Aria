use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::models::{
    AppSettings, DownloadRecord, LibraryState, LxSourceMeta, Track, UserPlaylist,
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
}

impl Storage {
    pub fn default_base_dir() -> PathBuf {
        dirs::data_dir()
            .or_else(dirs::data_local_dir)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Aria")
    }

    pub fn new_default() -> Result<Self, String> {
        Self::new_in_dir(Self::default_base_dir())
    }

    pub fn new_in_dir(base_dir: PathBuf) -> Result<Self, String> {
        fs::create_dir_all(&base_dir)
            .map_err(|e| format!("Failed to create storage dir {}: {e}", base_dir.display()))?;
        let lx_dir = base_dir.join("lx_sources");
        fs::create_dir_all(&lx_dir)
            .map_err(|e| format!("Failed to create lx_sources dir {}: {e}", lx_dir.display()))?;

        let library_path = base_dir.join("library.json");
        let mut library: LibraryState = read_json_or_default(&library_path)?;
        if library.settings.download_dir.trim().is_empty() {
            let dl_dir = dirs::audio_dir()
                .map(|p| p.join("Aria"))
                .unwrap_or_else(|| base_dir.join("downloads"));
            library.settings.download_dir = dl_dir.to_string_lossy().to_string();
        }

        let downloads_path = base_dir.join("downloads.json");
        let downloads: Vec<DownloadRecord> = read_json_or_default(&downloads_path)?;

        let lx_index_path = lx_dir.join("index.json");
        let lx_sources: Vec<LxSourceMeta> = read_json_or_default(&lx_index_path)?;

        Ok(Self {
            base_dir,
            library: Arc::new(RwLock::new(library)),
            downloads: Arc::new(RwLock::new(downloads)),
            lx_sources: Arc::new(RwLock::new(lx_sources)),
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

    pub fn save_settings(&self, mut settings: AppSettings) -> Result<AppSettings, String> {
        if settings.download_dir.trim().is_empty() {
            settings.download_dir = self
                .base_dir
                .join("downloads")
                .to_string_lossy()
                .to_string();
        }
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
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err("Playlist name cannot be empty".to_string());
        }
        let playlist = UserPlaylist {
            id: uuid::Uuid::new_v4().to_string(),
            name: trimmed.to_string(),
            created_at: now_epoch_secs(),
            tracks: Vec::new(),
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

    pub fn record_download(&self, record: DownloadRecord) -> Result<DownloadRecord, String> {
        let snapshot = {
            let mut guard = self.downloads.write().map_err(|e| e.to_string())?;
            guard.retain(|d| d.file_path != record.file_path);
            guard.insert(0, record.clone());
            guard.clone()
        };
        self.persist_downloads(&snapshot)?;
        Ok(record)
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

            // Clear active_lx_source_id if it pointed to the removed source
            let mut cleared_lib = None;
            {
                let mut lib_guard = self.library.write().map_err(|e| e.to_string())?;
                if lib_guard.settings.active_lx_source_id.as_deref() == Some(id) {
                    lib_guard.settings.active_lx_source_id = None;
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
        if let Some(ref target_id) = id {
            let exists = self
                .lx_sources
                .read()
                .map_err(|e| e.to_string())?
                .iter()
                .any(|s| &s.id == target_id);
            if !exists {
                return Err(format!("LX source not found: {target_id}"));
            }
        }
        let snapshot = {
            let mut guard = self.library.write().map_err(|e| e.to_string())?;
            guard.settings.active_lx_source_id = id.clone();
            guard.clone()
        };
        self.persist_library(&snapshot)?;
        Ok(id)
    }

    pub fn get_lx_source_script(&self, id: &str) -> Result<String, String> {
        if id.contains('/') || id.contains('\\') || id.contains("..") {
            return Err("Invalid LX source id".to_string());
        }
        let script_path = self.lx_sources_dir().join(format!("{id}.js"));
        fs::read_to_string(&script_path)
            .map_err(|e| format!("Failed to read LX source script {id}: {e}"))
    }

    fn persist_library(&self, state: &LibraryState) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(state).map_err(|e| e.to_string())?;
        atomic_write_bytes(&self.base_dir.join("library.json"), &bytes)
    }

    fn persist_downloads(&self, records: &[DownloadRecord]) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(records).map_err(|e| e.to_string())?;
        atomic_write_bytes(&self.base_dir.join("downloads.json"), &bytes)
    }

    fn persist_lx_sources(&self, sources: &[LxSourceMeta]) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(sources).map_err(|e| e.to_string())?;
        atomic_write_bytes(&self.lx_sources_dir().join("index.json"), &bytes)
    }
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

fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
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
