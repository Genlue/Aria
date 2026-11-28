use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use futures_util::StreamExt;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::tag::Accessor;
use tokio::io::AsyncWriteExt;

use crate::models::{DownloadRecord, Track};
use crate::storage::{now_epoch_secs, Storage};

const AUDIO_EXTENSIONS: &[&str] = &["mp3", "flac", "wav", "m4a", "ogg", "opus"];

/// 解析下载落盘路径。
///
/// 同一首歌重复下载时必须复用同一个文件，而不是生成 `歌名_<id>` 副本——
/// 否则「已下载歌曲」里会出现两条一模一样的记录（例如两条「周杰伦 - 屋顶」）。
fn resolve_download_target(
    dl_dir: &Path,
    storage: &Storage,
    track: &Track,
    ext: &str,
) -> PathBuf {
    // 1. 该曲目已有下载记录且扩展名一致：直接覆盖原文件
    if let Some(rec) = storage.find_download_by_track(track) {
        let existing = PathBuf::from(&rec.file_path);
        let same_ext = existing
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case(ext))
            .unwrap_or(false);
        let same_dir = existing.parent().map(|p| p == dl_dir).unwrap_or(false);
        if same_ext && same_dir {
            return existing;
        }
    }

    let base_name = sanitize_filename(&format!("{} - {}", track.artist, track.name));
    let primary = dl_dir.join(format!("{base_name}.{ext}"));
    if !primary.exists() {
        return primary;
    }

    // 2. 同名文件存在但没有归属别的曲目（历史遗留 / 记录已丢失）：直接覆盖，避免再生成副本
    let track_key = format!("{}:{}", track.source, track.id);
    let occupied_by_other = storage.list_downloads().iter().any(|d| {
        PathBuf::from(&d.file_path) == primary
            && format!("{}:{}", d.track.source, d.track.id) != track_key
    });
    if !occupied_by_other {
        return primary;
    }

    // 3. 同名文件已被别的曲目占用：加音源后缀，避免相互覆盖
    let source_suffix = if track.source.trim().is_empty() {
        "alt".to_string()
    } else {
        sanitize_filename(&track.source)
    };
    let by_source = dl_dir.join(format!("{base_name} [{source_suffix}].{ext}"));
    if !by_source.exists() {
        return by_source;
    }
    dl_dir.join(format!(
        "{base_name} [{source_suffix}-{}].{ext}",
        sanitize_filename(&track.id)
    ))
}

pub fn is_supported_audio_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| {
            let lower = ext.to_ascii_lowercase();
            AUDIO_EXTENSIONS.contains(&lower.as_str())
        })
        .unwrap_or(false)
}

pub fn scan_folder(folder: &Path) -> Result<Vec<Track>, String> {
    if !folder.exists() {
        return Err(format!("Folder does not exist: {}", folder.display()));
    }
    if !folder.is_dir() {
        return Err(format!("Path is not a directory: {}", folder.display()));
    }

    let mut files = Vec::new();
    collect_audio_files(folder, &mut files, 0);
    files.sort();

    let tracks = files.into_iter().map(|p| track_from_file(&p)).collect();
    Ok(tracks)
}

pub fn list_all_local_tracks(folders: &[String]) -> Vec<Track> {
    let mut tracks = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for folder in folders {
        if let Ok(found) = scan_folder(Path::new(folder)) {
            for t in found {
                if seen.insert(t.id.clone()) {
                    tracks.push(t);
                }
            }
        }
    }
    tracks
}

fn collect_audio_files(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 8 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_audio_files(&path, out, depth + 1);
        } else if path.is_file() && is_supported_audio_file(&path) {
            out.push(path);
        }
    }
}

pub fn track_from_file(path: &Path) -> Track {
    let full_path = path
        .canonicalize()
        .unwrap_or_else(|_| path.to_path_buf())
        .to_string_lossy()
        .to_string();

    let (fallback_artist, fallback_title) = parse_filename_artist_title(path);
    let mut title = fallback_title;
    let mut artist = fallback_artist;
    let mut album = String::from("Local Music");
    let mut duration_ms = 0u64;
    let mut genre: Option<String> = None;
    let mut year: Option<u32> = None;
    let mut track_number: Option<u32> = None;
    let mut comment: Option<String> = None;

    if let Ok(tagged) = lofty::read_from_path(path) {
        duration_ms = tagged.properties().duration().as_millis() as u64;
        if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
            if let Some(t) = tag.title().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
                title = t;
            }
            if let Some(a) = tag.artist().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
                artist = a;
            }
            if let Some(al) = tag.album().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
                album = al;
            }
            genre = tag
                .genre()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            year = tag.year();
            track_number = tag.track();
            comment = tag
                .comment()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
        }
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("mp3")
        .to_ascii_lowercase();

    let quality = if ext == "flac" || ext == "wav" {
        "flac".to_string()
    } else {
        "320k".to_string()
    };

    let mut extra = serde_json::json!({
        "filePath": full_path,
        "ext": ext,
    });
    if let Some(obj) = extra.as_object_mut() {
        if let Some(g) = genre {
            obj.insert("genre".to_string(), serde_json::Value::String(g));
        }
        if let Some(y) = year {
            obj.insert("year".to_string(), serde_json::Value::from(y));
        }
        if let Some(tn) = track_number {
            obj.insert("trackNumber".to_string(), serde_json::Value::from(tn));
        }
        if let Some(c) = comment {
            obj.insert("comment".to_string(), serde_json::Value::String(c));
        }
    }

    Track {
        id: full_path.clone(),
        source: "local".to_string(),
        name: title,
        artist,
        album,
        duration_ms,
        cover_url: None,
        qualities: vec![quality],
        extra,
    }
}

pub fn parse_filename_artist_title(path: &Path) -> (String, String) {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Unknown Track")
        .trim();

    if let Some((left, right)) = stem.split_once(" - ") {
        let artist = left.trim();
        let title = right.trim();
        if !artist.is_empty() && !title.is_empty() {
            return (artist.to_string(), title.to_string());
        }
    }

    ("Unknown Artist".to_string(), stem.to_string())
}

pub async fn copy_cached_to_download(
    storage: &Storage,
    track: &Track,
    cached_path: &Path,
    quality: &str,
) -> Result<DownloadRecord, String> {
    let settings = storage.get_settings();
    let dl_dir = if settings.download_dir.trim().is_empty() {
        storage.base_dir().join("downloads")
    } else {
        PathBuf::from(&settings.download_dir)
    };
    tokio::fs::create_dir_all(&dl_dir)
        .await
        .map_err(|e| format!("Failed to create download dir {}: {e}", dl_dir.display()))?;

    let ext = cached_path
        .extension()
        .and_then(|e| e.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("mp3");
    let target_path = resolve_download_target(&dl_dir, storage, track, ext);

    let size_bytes = tokio::fs::copy(cached_path, &target_path)
        .await
        .map_err(|e| format!("Failed to copy cached file to {}: {e}", target_path.display()))?;

    let record = DownloadRecord {
        id: uuid::Uuid::new_v4().to_string(),
        track: track.clone(),
        file_path: target_path.to_string_lossy().to_string(),
        size_bytes,
        quality: quality.to_string(),
        downloaded_at: now_epoch_secs(),
    };
    storage.record_download(record)
}

pub async fn download_track_to_disk(
    storage: &Storage,
    track: &Track,
    stream_url: &str,
    headers: &HashMap<String, String>,
    quality: &str,
) -> Result<DownloadRecord, String> {
    if stream_url.trim().is_empty() {
        return Err("No playable stream URL available for download".to_string());
    }

    let settings = storage.get_settings();
    let dl_dir = if settings.download_dir.trim().is_empty() {
        storage.base_dir().join("downloads")
    } else {
        PathBuf::from(&settings.download_dir)
    };
    tokio::fs::create_dir_all(&dl_dir)
        .await
        .map_err(|e| format!("Failed to create download dir {}: {e}", dl_dir.display()))?;

    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::limited(10))
        .timeout(Duration::from_secs(180))
        .build()
        .map_err(|e| e.to_string())?;

    let mut req = client.get(stream_url);
    let mut has_ua = false;
    for (k, v) in headers {
        if k.eq_ignore_ascii_case("user-agent") {
            has_ua = true;
        }
        req = req.header(k.as_str(), v.as_str());
    }
    if !has_ua {
        req = req.header(
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/124.0.0.0 Safari/537.36",
        );
    }

    let resp = req
        .send()
        .await
        .map_err(|e| format!("Download request failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Download failed with HTTP {}", resp.status()));
    }

    let content_type = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();

    let ext = infer_download_ext(stream_url, &content_type, quality);
    let target_path = resolve_download_target(&dl_dir, storage, track, ext);

    let tmp_path = target_path.with_extension(format!("{ext}.part"));
    let mut file = tokio::fs::File::create(&tmp_path)
        .await
        .map_err(|e| format!("Failed to create {}: {e}", tmp_path.display()))?;

    let mut total_written: u64 = 0;
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        match chunk {
            Ok(bytes) => {
                if let Err(e) = file.write_all(&bytes).await {
                    drop(file);
                    let _ = tokio::fs::remove_file(&tmp_path).await;
                    return Err(format!("Failed to write {}: {e}", target_path.display()));
                }
                total_written += bytes.len() as u64;
            }
            Err(e) => {
                drop(file);
                let _ = tokio::fs::remove_file(&tmp_path).await;
                return Err(format!("Failed reading download stream: {e}"));
            }
        }
    }

    if total_written == 0 {
        drop(file);
        let _ = tokio::fs::remove_file(&tmp_path).await;
        return Err("Downloaded file was empty".to_string());
    }

    file.flush().await.map_err(|e| e.to_string())?;
    drop(file);

    if let Err(e) = tokio::fs::rename(&tmp_path, &target_path).await {
        let _ = tokio::fs::remove_file(&tmp_path).await;
        return Err(format!("Failed to finalize {}: {e}", target_path.display()));
    }

    let record = DownloadRecord {
        id: uuid::Uuid::new_v4().to_string(),
        track: track.clone(),
        file_path: target_path.to_string_lossy().to_string(),
        size_bytes: total_written,
        quality: quality.to_string(),
        downloaded_at: now_epoch_secs(),
    };
    storage.record_download(record)
}

fn infer_download_ext(url: &str, content_type: &str, quality: &str) -> &'static str {
    let ct = content_type.to_ascii_lowercase();
    if ct.contains("flac") {
        return "flac";
    }
    if ct.contains("mp4") || ct.contains("aac") {
        return "m4a";
    }
    if ct.contains("ogg") {
        return "ogg";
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

fn sanitize_filename(name: &str) -> String {
    let sanitized: String = name
        .chars()
        .map(|c| match c {
            '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            _ => c,
        })
        .collect();
    let trimmed = sanitized.trim();
    if trimmed.is_empty() {
        "Aria_Track".to_string()
    } else {
        trimmed.chars().take(120).collect()
    }
}
