use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

use crate::backup;
use crate::cache::CacheManager;
use crate::local_music;
use crate::models::{
    BackupBundle, BackupImportMode, BackupScopeSelection, LibraryTrackMatch, PlayerRuntimeStatus,
    Track,
};
use crate::sources::MusicEngine;
use crate::storage::{atomic_write_bytes, now_epoch_secs, Storage};

pub type EventEmitter = Arc<dyn Fn(&str, Value) + Send + Sync>;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IpcDiscoveryInfo {
    pub pid: u32,
    pub port: u16,
    pub token: String,
    pub version: String,
    pub started_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RpcRequest {
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RpcResponse {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Clone)]
pub struct ActionContext {
    pub storage: Storage,
    pub cache: CacheManager,
    pub music_engine: MusicEngine,
    pub player_status: Option<Arc<RwLock<PlayerRuntimeStatus>>>,
    pub emitter: Option<EventEmitter>,
}

#[derive(Clone)]
pub struct IpcServer {
    discovery_path: PathBuf,
    info: IpcDiscoveryInfo,
}

impl IpcServer {
    pub async fn start(
        storage: Storage,
        cache: CacheManager,
        music_engine: MusicEngine,
        player_status: Arc<RwLock<PlayerRuntimeStatus>>,
        emitter: EventEmitter,
    ) -> Result<Self, String> {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|e| format!("Failed to bind IPC server: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("Failed to read IPC port: {e}"))?
            .port();

        let token = format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
        let info = IpcDiscoveryInfo {
            pid: std::process::id(),
            port,
            token,
            version: env!("CARGO_PKG_VERSION").to_string(),
            started_at: now_epoch_secs(),
        };

        let discovery_path = storage.base_dir().join("ipc.json");
        let bytes = serde_json::to_vec_pretty(&info).map_err(|e| e.to_string())?;
        atomic_write_bytes(&discovery_path, &bytes)?;

        let ctx = ActionContext {
            storage,
            cache,
            music_engine,
            player_status: Some(player_status),
            emitter: Some(emitter),
        };
        let expected_token = info.token.clone();
        let server_info = info.clone();

        tokio::spawn(async move {
            loop {
                match listener.accept().await {
                    Ok((stream, _addr)) => {
                        let ctx_clone = ctx.clone();
                        let tok = expected_token.clone();
                        let meta = server_info.clone();
                        tokio::spawn(async move {
                            let _ = handle_ipc_connection(stream, ctx_clone, tok, meta).await;
                        });
                    }
                    Err(_) => {
                        tokio::time::sleep(Duration::from_millis(50)).await;
                    }
                }
            }
        });

        Ok(Self {
            discovery_path,
            info,
        })
    }

    pub fn info(&self) -> &IpcDiscoveryInfo {
        &self.info
    }

    pub fn cleanup(&self) {
        if let Ok(content) = fs::read_to_string(&self.discovery_path) {
            if let Ok(disk_info) = serde_json::from_str::<IpcDiscoveryInfo>(&content) {
                if disk_info.pid == self.info.pid && disk_info.token == self.info.token {
                    let _ = fs::remove_file(&self.discovery_path);
                }
            }
        }
    }
}

pub fn read_discovery_file(base_dir: &Path) -> Option<IpcDiscoveryInfo> {
    let path = base_dir.join("ipc.json");
    let content = fs::read_to_string(path).ok()?;
    serde_json::from_str(&content).ok()
}

pub async fn connect_if_running(base_dir: &Path) -> Option<IpcClient> {
    let info = read_discovery_file(base_dir)?;
    let client = IpcClient::new(info).ok()?;
    if client.health().await.is_ok() {
        Some(client)
    } else {
        None
    }
}

#[derive(Clone)]
pub struct IpcClient {
    info: IpcDiscoveryInfo,
    http: reqwest::Client,
}

impl IpcClient {
    pub fn new(info: IpcDiscoveryInfo) -> Result<Self, String> {
        let http = reqwest::Client::builder()
            .no_proxy()
            .connect_timeout(Duration::from_millis(500))
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| format!("Failed to create IPC HTTP client: {e}"))?;
        Ok(Self { info, http })
    }

    pub fn info(&self) -> &IpcDiscoveryInfo {
        &self.info
    }

    pub async fn health(&self) -> Result<Value, String> {
        let url = format!("http://127.0.0.1:{}/health", self.info.port);
        let resp = self
            .http
            .get(url)
            .bearer_auth(&self.info.token)
            .timeout(Duration::from_millis(700))
            .send()
            .await
            .map_err(|e| format!("IPC health check failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("IPC health returned HTTP {}", resp.status()));
        }
        resp.json::<Value>()
            .await
            .map_err(|e| format!("Invalid IPC health response: {e}"))
    }

    pub async fn call(&self, method: &str, params: Value) -> Result<Value, String> {
        let url = format!("http://127.0.0.1:{}/rpc", self.info.port);
        let req = RpcRequest {
            method: method.to_string(),
            params,
        };
        let resp = self
            .http
            .post(url)
            .bearer_auth(&self.info.token)
            .json(&req)
            .send()
            .await
            .map_err(|e| format!("IPC request failed: {e}"))?;
        let status = resp.status();
        let body: RpcResponse = resp
            .json()
            .await
            .map_err(|e| format!("Invalid IPC RPC response (HTTP {status}): {e}"))?;
        if body.ok {
            Ok(body.result.unwrap_or(Value::Null))
        } else {
            Err(body
                .error
                .unwrap_or_else(|| format!("IPC call '{method}' failed (HTTP {status})")))
        }
    }
}

async fn handle_ipc_connection(
    stream: TcpStream,
    ctx: ActionContext,
    expected_token: String,
    meta: IpcDiscoveryInfo,
) -> Result<(), String> {
    let (reader_half, mut writer) = stream.into_split();
    let mut reader = BufReader::new(reader_half);

    let mut request_line = String::new();
    let n = reader
        .read_line(&mut request_line)
        .await
        .map_err(|e| e.to_string())?;
    if n == 0 {
        return Ok(());
    }

    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_ascii_uppercase();
    let raw_path = parts.next().unwrap_or("");
    let path = raw_path.split('?').next().unwrap_or(raw_path);

    let mut content_length: usize = 0;
    let mut auth_header = String::new();
    loop {
        let mut line = String::new();
        let read = reader.read_line(&mut line).await.map_err(|e| e.to_string())?;
        if read == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim();
            if key == "content-length" {
                content_length = val.parse::<usize>().unwrap_or(0);
            } else if key == "authorization" {
                auth_header = val.to_string();
            }
        }
    }

    let provided_token = auth_header
        .strip_prefix("Bearer ")
        .or_else(|| auth_header.strip_prefix("bearer "))
        .unwrap_or("")
        .trim();

    if provided_token != expected_token {
        let resp = RpcResponse {
            ok: false,
            result: None,
            error: Some("Unauthorized IPC token".to_string()),
        };
        return write_json_response(&mut writer, 401, &resp).await;
    }

    if method == "GET" && path == "/health" {
        let payload = json!({
            "ok": true,
            "pid": meta.pid,
            "port": meta.port,
            "version": meta.version,
        });
        return write_json_response(&mut writer, 200, &payload).await;
    }

    if method != "POST" || path != "/rpc" {
        let resp = RpcResponse {
            ok: false,
            result: None,
            error: Some("Not Found".to_string()),
        };
        return write_json_response(&mut writer, 404, &resp).await;
    }

    const MAX_BODY: usize = 32 * 1024 * 1024;
    if content_length > MAX_BODY {
        let resp = RpcResponse {
            ok: false,
            result: None,
            error: Some("IPC request body too large".to_string()),
        };
        return write_json_response(&mut writer, 413, &resp).await;
    }

    let mut body = vec![0u8; content_length];
    if content_length > 0 {
        reader
            .read_exact(&mut body)
            .await
            .map_err(|e| format!("Failed reading IPC body: {e}"))?;
    }

    let rpc_req: RpcRequest = match serde_json::from_slice(&body) {
        Ok(r) => r,
        Err(e) => {
            let resp = RpcResponse {
                ok: false,
                result: None,
                error: Some(format!("Invalid JSON RPC request: {e}")),
            };
            return write_json_response(&mut writer, 400, &resp).await;
        }
    };

    match dispatch_action(&ctx, &rpc_req.method, rpc_req.params).await {
        Ok(result) => {
            let resp = RpcResponse {
                ok: true,
                result: Some(result),
                error: None,
            };
            write_json_response(&mut writer, 200, &resp).await
        }
        Err(err) => {
            let resp = RpcResponse {
                ok: false,
                result: None,
                error: Some(err),
            };
            write_json_response(&mut writer, 200, &resp).await
        }
    }
}

async fn write_json_response<W: AsyncWriteExt + Unpin, T: Serialize>(
    writer: &mut W,
    status: u16,
    payload: &T,
) -> Result<(), String> {
    let body = serde_json::to_vec(payload).map_err(|e| e.to_string())?;
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        413 => "Payload Too Large",
        _ => "Error",
    };
    let header = format!(
        "HTTP/1.1 {status} {reason}\r\n\
         Content-Type: application/json; charset=utf-8\r\n\
         Content-Length: {}\r\n\
         Connection: close\r\n\r\n",
        body.len()
    );
    writer
        .write_all(header.as_bytes())
        .await
        .map_err(|e| e.to_string())?;
    writer.write_all(&body).await.map_err(|e| e.to_string())?;
    let _ = writer.flush().await;
    Ok(())
}

fn notify_library_updated(ctx: &ActionContext, reason: &str) {
    let keys = ctx.storage.protected_library_track_keys();
    ctx.cache.set_protected_library_keys(keys.clone());
    ctx.cache.prune_library_downloads(&keys);
    if let Some(ref emit) = ctx.emitter {
        emit("library-updated", json!({ "reason": reason }));
    }
}

fn str_param(params: &Value, key: &str) -> String {
    params
        .get(key)
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}

fn opt_str_param(params: &Value, key: &str) -> Option<String> {
    params
        .get(key)
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .filter(|s| !s.trim().is_empty())
}

fn bool_param(params: &Value, key: &str, default: bool) -> bool {
    params
        .get(key)
        .and_then(|v| v.as_bool())
        .unwrap_or(default)
}

fn usize_param(params: &Value, key: &str) -> Option<usize> {
    params
        .get(key)
        .and_then(|v| v.as_u64())
        .map(|n| n as usize)
}

fn u32_param(params: &Value, key: &str, default: u32) -> u32 {
    params
        .get(key)
        .and_then(|v| v.as_u64())
        .map(|n| n as u32)
        .unwrap_or(default)
}

fn string_list_param(params: &Value, key: &str) -> Vec<String> {
    params
        .get(key)
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

fn tracks_param(params: &Value, key: &str) -> Result<Vec<Track>, String> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(v) => serde_json::from_value::<Vec<Track>>(v.clone())
            .map_err(|e| format!("Invalid '{key}' tracks payload: {e}")),
    }
}

async fn resolve_tracks_from_params(
    ctx: &ActionContext,
    params: &Value,
) -> Result<(Vec<Track>, Vec<String>), String> {
    let mut tracks = tracks_param(params, "tracks")?;
    let refs = string_list_param(params, "refs");
    let mut missing = Vec::new();
    if !refs.is_empty() {
        let folders = ctx.storage.get_settings().local_folders;
        let local_tracks = if folders.is_empty() {
            Vec::new()
        } else {
            tokio::task::spawn_blocking(move || local_music::list_all_local_tracks(&folders))
                .await
                .unwrap_or_default()
        };
        for spec in refs {
            if let Some(t) = ctx.storage.resolve_track_by_ref(&spec, &local_tracks) {
                tracks.push(t);
            } else {
                missing.push(spec);
            }
        }
    }
    Ok((tracks, missing))
}

async fn resolve_single_track_from_params(
    ctx: &ActionContext,
    params: &Value,
) -> Result<Track, String> {
    if let Some(v) = params.get("track").filter(|v| !v.is_null()) {
        return serde_json::from_value::<Track>(v.clone())
            .map_err(|e| format!("Invalid 'track' payload: {e}"));
    }
    let spec = str_param(params, "ref");
    if !spec.trim().is_empty() {
        let folders = ctx.storage.get_settings().local_folders;
        let local_tracks = if folders.is_empty() {
            Vec::new()
        } else {
            tokio::task::spawn_blocking(move || local_music::list_all_local_tracks(&folders))
                .await
                .unwrap_or_default()
        };
        if let Some(t) = ctx.storage.resolve_track_by_ref(&spec, &local_tracks) {
            return Ok(t);
        }
        // Allow constructing minimal Track from "source:id" + optional name/artist
        if let Some((source, id)) = spec.split_once(':') {
            let source = source.trim().to_string();
            let id = id.trim().to_string();
            if !source.is_empty() && !id.is_empty() {
                return Ok(Track {
                    id,
                    source,
                    name: str_param(params, "name"),
                    artist: str_param(params, "artist"),
                    album: str_param(params, "album"),
                    duration_ms: 0,
                    cover_url: None,
                    qualities: Vec::new(),
                    extra: Value::Null,
                });
            }
        }
        return Err(format!("Track reference not found in library or local music: {spec}"));
    }
    Err("Missing 'track' or 'ref' parameter".to_string())
}

fn slice_list<T: Clone>(items: Vec<T>, offset: usize, limit: Option<usize>) -> (Vec<T>, usize) {
    let total = items.len();
    let iter = items.into_iter().skip(offset);
    let sliced: Vec<T> = match limit {
        Some(lim) => iter.take(lim).collect(),
        None => iter.collect(),
    };
    (sliced, total)
}

pub async fn dispatch_action(
    ctx: &ActionContext,
    method: &str,
    params: Value,
) -> Result<Value, String> {
    match method {
        "summary" => Ok(serde_json::to_value(ctx.storage.summary()).map_err(|e| e.to_string())?),

        "library.search" => {
            let query = str_param(&params, "query");
            let scope = opt_str_param(&params, "scope").unwrap_or_else(|| "all".to_string());
            let mut matches = ctx.storage.find_tracks_in_library(&query, &scope);
            let scope_lower = scope.to_ascii_lowercase();
            if matches!(scope_lower.as_str(), "all" | "local") {
                let folders = ctx.storage.get_settings().local_folders;
                if !folders.is_empty() {
                    let local = tokio::task::spawn_blocking(move || {
                        local_music::list_all_local_tracks(&folders)
                    })
                    .await
                    .unwrap_or_default();
                    let q = query.trim().to_ascii_lowercase();
                    for t in local {
                        let key = format!("{}:{}", t.source, t.id).to_ascii_lowercase();
                        if q.is_empty()
                            || t.name.to_ascii_lowercase().contains(&q)
                            || t.artist.to_ascii_lowercase().contains(&q)
                            || t.album.to_ascii_lowercase().contains(&q)
                            || key.contains(&q)
                        {
                            matches.push(LibraryTrackMatch {
                                location: "local".to_string(),
                                playlist_id: None,
                                playlist_name: None,
                                track: t,
                            });
                        }
                    }
                }
            }
            let offset = usize_param(&params, "offset").unwrap_or(0);
            let limit = usize_param(&params, "limit");
            let (items, total) = slice_list(matches, offset, limit);
            Ok(json!({ "total": total, "offset": offset, "matches": items }))
        }

        "favorites.list" => {
            let query = str_param(&params, "query").trim().to_ascii_lowercase();
            let offset = usize_param(&params, "offset").unwrap_or(0);
            let limit = usize_param(&params, "limit");
            let favs: Vec<Track> = ctx
                .storage
                .get_library()
                .favorites
                .into_iter()
                .filter(|t| {
                    if query.is_empty() {
                        true
                    } else {
                        t.name.to_ascii_lowercase().contains(&query)
                            || t.artist.to_ascii_lowercase().contains(&query)
                            || t.album.to_ascii_lowercase().contains(&query)
                            || format!("{}:{}", t.source, t.id)
                                .to_ascii_lowercase()
                                .contains(&query)
                    }
                })
                .collect();
            let (tracks, total) = slice_list(favs, offset, limit);
            Ok(json!({ "total": total, "offset": offset, "tracks": tracks }))
        }

        "favorites.add" => {
            let dry_run = bool_param(&params, "dryRun", false);
            let (tracks, missing) = resolve_tracks_from_params(ctx, &params).await?;
            if !missing.is_empty() {
                return Err(format!("Unresolved track references: {}", missing.join(", ")));
            }
            if dry_run {
                let existing = ctx.storage.get_library().favorites;
                let mut would_add = 0usize;
                let mut would_skip = 0usize;
                for t in &tracks {
                    if existing
                        .iter()
                        .any(|e| e.id == t.id && e.source == t.source)
                    {
                        would_skip += 1;
                    } else {
                        would_add += 1;
                    }
                }
                return Ok(json!({
                    "dryRun": true,
                    "added": would_add,
                    "skipped": would_skip,
                    "total": existing.len() + would_add,
                }));
            }
            let (added, skipped, total) = ctx.storage.add_favorites(tracks)?;
            if added > 0 {
                notify_library_updated(ctx, "favorites.add");
            }
            Ok(json!({ "added": added, "skipped": skipped, "total": total }))
        }

        "favorites.remove" => {
            let dry_run = bool_param(&params, "dryRun", false);
            let refs = string_list_param(&params, "refs");
            if dry_run {
                let existing = ctx.storage.get_library().favorites;
                let would_remove = existing
                    .iter()
                    .filter(|t| {
                        refs.iter()
                            .any(|spec| crate::storage::track_matches_ref(t, spec))
                    })
                    .count();
                return Ok(json!({
                    "dryRun": true,
                    "removed": would_remove,
                    "total": existing.len().saturating_sub(would_remove),
                }));
            }
            let (removed, total) = ctx.storage.remove_favorites(&refs)?;
            if removed > 0 {
                notify_library_updated(ctx, "favorites.remove");
            }
            Ok(json!({ "removed": removed, "total": total }))
        }

        "playlist.list" => {
            let summary = ctx.storage.summary();
            Ok(json!({ "playlists": summary.playlists }))
        }

        "playlist.show" => {
            let playlist_ref = str_param(&params, "playlist");
            let pl = ctx.storage.resolve_playlist(&playlist_ref)?;
            let query = str_param(&params, "query").trim().to_ascii_lowercase();
            let offset = usize_param(&params, "offset").unwrap_or(0);
            let limit = usize_param(&params, "limit");
            let filtered: Vec<Track> = pl
                .tracks
                .into_iter()
                .filter(|t| {
                    if query.is_empty() {
                        true
                    } else {
                        t.name.to_ascii_lowercase().contains(&query)
                            || t.artist.to_ascii_lowercase().contains(&query)
                            || t.album.to_ascii_lowercase().contains(&query)
                            || format!("{}:{}", t.source, t.id)
                                .to_ascii_lowercase()
                                .contains(&query)
                    }
                })
                .collect();
            let (tracks, filtered_total) = slice_list(filtered, offset, limit);
            Ok(json!({
                "id": pl.id,
                "name": pl.name,
                "createdAt": pl.created_at,
                "total": filtered_total,
                "offset": offset,
                "tracks": tracks,
            }))
        }

        "playlist.create" => {
            let name = str_param(&params, "name");
            if bool_param(&params, "dryRun", false) {
                return Ok(json!({ "dryRun": true, "name": name.trim() }));
            }
            let pl = ctx.storage.create_playlist(name)?;
            notify_library_updated(ctx, "playlist.create");
            Ok(serde_json::to_value(pl).map_err(|e| e.to_string())?)
        }

        "playlist.rename" => {
            let playlist_ref = str_param(&params, "playlist");
            let new_name = str_param(&params, "name");
            if bool_param(&params, "dryRun", false) {
                let pl = ctx.storage.resolve_playlist(&playlist_ref)?;
                return Ok(json!({
                    "dryRun": true,
                    "id": pl.id,
                    "oldName": pl.name,
                    "newName": new_name.trim(),
                }));
            }
            let pl = ctx.storage.rename_playlist(&playlist_ref, new_name)?;
            notify_library_updated(ctx, "playlist.rename");
            Ok(serde_json::to_value(pl).map_err(|e| e.to_string())?)
        }

        "playlist.delete" => {
            let playlist_ref = str_param(&params, "playlist");
            if bool_param(&params, "dryRun", false) {
                let pl = ctx.storage.resolve_playlist(&playlist_ref)?;
                return Ok(json!({
                    "dryRun": true,
                    "id": pl.id,
                    "name": pl.name,
                    "trackCount": pl.tracks.len(),
                }));
            }
            let removed = ctx.storage.delete_playlist_by_ref(&playlist_ref)?;
            notify_library_updated(ctx, "playlist.delete");
            Ok(json!({
                "deleted": true,
                "id": removed.id,
                "name": removed.name,
                "trackCount": removed.tracks.len(),
            }))
        }

        "playlist.add" => {
            let playlist_ref = str_param(&params, "playlist");
            let dry_run = bool_param(&params, "dryRun", false);
            let (tracks, missing) = resolve_tracks_from_params(ctx, &params).await?;
            if !missing.is_empty() {
                return Err(format!("Unresolved track references: {}", missing.join(", ")));
            }
            if dry_run {
                let pl = ctx.storage.resolve_playlist(&playlist_ref)?;
                let mut added = 0usize;
                let mut skipped = 0usize;
                for t in &tracks {
                    if pl.tracks.iter().any(|e| e.id == t.id && e.source == t.source) {
                        skipped += 1;
                    } else {
                        added += 1;
                    }
                }
                return Ok(json!({
                    "dryRun": true,
                    "playlistId": pl.id,
                    "playlistName": pl.name,
                    "added": added,
                    "skipped": skipped,
                    "total": pl.tracks.len() + added,
                }));
            }
            let (pl, added, skipped) = ctx.storage.add_tracks_to_playlist(&playlist_ref, tracks)?;
            if added > 0 {
                notify_library_updated(ctx, "playlist.add");
            }
            Ok(json!({
                "playlistId": pl.id,
                "playlistName": pl.name,
                "added": added,
                "skipped": skipped,
                "total": pl.tracks.len(),
            }))
        }

        "playlist.remove" => {
            let playlist_ref = str_param(&params, "playlist");
            let refs = string_list_param(&params, "refs");
            if bool_param(&params, "dryRun", false) {
                let pl = ctx.storage.resolve_playlist(&playlist_ref)?;
                let removed = pl
                    .tracks
                    .iter()
                    .filter(|t| {
                        refs.iter()
                            .any(|spec| crate::storage::track_matches_ref(t, spec))
                    })
                    .count();
                return Ok(json!({
                    "dryRun": true,
                    "playlistId": pl.id,
                    "playlistName": pl.name,
                    "removed": removed,
                    "total": pl.tracks.len().saturating_sub(removed),
                }));
            }
            let (pl, removed) = ctx
                .storage
                .remove_tracks_from_playlist(&playlist_ref, &refs)?;
            if removed > 0 {
                notify_library_updated(ctx, "playlist.remove");
            }
            Ok(json!({
                "playlistId": pl.id,
                "playlistName": pl.name,
                "removed": removed,
                "total": pl.tracks.len(),
            }))
        }

        "playlist.clear" => {
            let playlist_ref = str_param(&params, "playlist");
            if bool_param(&params, "dryRun", false) {
                let pl = ctx.storage.resolve_playlist(&playlist_ref)?;
                return Ok(json!({
                    "dryRun": true,
                    "playlistId": pl.id,
                    "playlistName": pl.name,
                    "wouldClear": pl.tracks.len(),
                }));
            }
            let pl = ctx.storage.clear_playlist(&playlist_ref)?;
            notify_library_updated(ctx, "playlist.clear");
            Ok(json!({
                "playlistId": pl.id,
                "playlistName": pl.name,
                "total": pl.tracks.len(),
            }))
        }

        "playlist.dedup" => {
            let playlist_ref = str_param(&params, "playlist");
            if bool_param(&params, "dryRun", false) {
                let pl = ctx.storage.resolve_playlist(&playlist_ref)?;
                let mut seen = std::collections::HashSet::new();
                let dups = pl
                    .tracks
                    .iter()
                    .filter(|t| !seen.insert(format!("{}:{}", t.source, t.id)))
                    .count();
                return Ok(json!({
                    "dryRun": true,
                    "playlistId": pl.id,
                    "playlistName": pl.name,
                    "removed": dups,
                    "total": pl.tracks.len().saturating_sub(dups),
                }));
            }
            let (pl, removed) = ctx.storage.dedup_playlist(&playlist_ref)?;
            if removed > 0 {
                notify_library_updated(ctx, "playlist.dedup");
            }
            Ok(json!({
                "playlistId": pl.id,
                "playlistName": pl.name,
                "removed": removed,
                "total": pl.tracks.len(),
            }))
        }

        "playlist.sort" => {
            let playlist_ref = str_param(&params, "playlist");
            let by = opt_str_param(&params, "by").unwrap_or_else(|| "name".to_string());
            let desc = bool_param(&params, "desc", false);
            if bool_param(&params, "dryRun", false) {
                let pl = ctx.storage.resolve_playlist(&playlist_ref)?;
                return Ok(json!({
                    "dryRun": true,
                    "playlistId": pl.id,
                    "playlistName": pl.name,
                    "by": by,
                    "desc": desc,
                    "total": pl.tracks.len(),
                }));
            }
            let pl = ctx.storage.sort_playlist(&playlist_ref, &by, desc)?;
            notify_library_updated(ctx, "playlist.sort");
            Ok(json!({
                "playlistId": pl.id,
                "playlistName": pl.name,
                "by": by,
                "desc": desc,
                "total": pl.tracks.len(),
            }))
        }

        "playlist.copy" | "playlist.move" => {
            let from = str_param(&params, "from");
            let to = str_param(&params, "to");
            let refs = string_list_param(&params, "refs");
            let all = bool_param(&params, "all", false);
            let move_tracks = method == "playlist.move";
            if bool_param(&params, "dryRun", false) {
                return Ok(json!({
                    "dryRun": true,
                    "from": from,
                    "to": to,
                    "moved": move_tracks,
                    "all": all,
                    "refsCount": refs.len(),
                }));
            }
            let res = ctx
                .storage
                .copy_or_move_tracks(&from, &to, &refs, move_tracks, all)?;
            if res.copied > 0 || res.removed_from_source > 0 {
                notify_library_updated(ctx, method);
            }
            Ok(serde_json::to_value(res).map_err(|e| e.to_string())?)
        }

        "history.list" => {
            let offset = usize_param(&params, "offset").unwrap_or(0);
            let limit = usize_param(&params, "limit");
            let hist = ctx.storage.get_library().history;
            let (tracks, total) = slice_list(hist, offset, limit);
            Ok(json!({ "total": total, "offset": offset, "tracks": tracks }))
        }

        "history.clear" => {
            if bool_param(&params, "dryRun", false) {
                let count = ctx.storage.get_library().history.len();
                return Ok(json!({ "dryRun": true, "wouldClear": count }));
            }
            ctx.storage.clear_history()?;
            notify_library_updated(ctx, "history.clear");
            Ok(json!({ "cleared": true }))
        }

        "local.list" => {
            let query = str_param(&params, "query").trim().to_ascii_lowercase();
            let folders = ctx.storage.get_settings().local_folders;
            let tracks = tokio::task::spawn_blocking(move || {
                local_music::list_all_local_tracks(&folders)
            })
            .await
            .map_err(|e| format!("Failed listing local tracks: {e}"))?;
            let filtered: Vec<Track> = tracks
                .into_iter()
                .filter(|t| {
                    if query.is_empty() {
                        true
                    } else {
                        t.name.to_ascii_lowercase().contains(&query)
                            || t.artist.to_ascii_lowercase().contains(&query)
                            || t.album.to_ascii_lowercase().contains(&query)
                            || t.id.to_ascii_lowercase().contains(&query)
                    }
                })
                .collect();
            let offset = usize_param(&params, "offset").unwrap_or(0);
            let limit = usize_param(&params, "limit");
            let (items, total) = slice_list(filtered, offset, limit);
            Ok(json!({ "total": total, "offset": offset, "tracks": items }))
        }

        "local.scan" => {
            let folder = str_param(&params, "folder");
            let folder_clone = folder.clone();
            let tracks = tokio::task::spawn_blocking(move || {
                local_music::scan_folder(Path::new(&folder_clone))
            })
            .await
            .map_err(|e| format!("Scan task failed: {e}"))??;
            ctx.storage.add_local_folder(&folder)?;
            notify_library_updated(ctx, "local.scan");
            Ok(json!({ "folder": folder, "count": tracks.len(), "tracks": tracks }))
        }

        "music.search" => {
            let source = opt_str_param(&params, "source").unwrap_or_else(|| "all".to_string());
            let keyword = str_param(&params, "keyword");
            let page = u32_param(&params, "page", 1).max(1);
            let limit = u32_param(&params, "limit", 20).clamp(1, 100);
            let cache_key = format!(
                "{}|{}|{}|{}",
                source.trim().to_ascii_lowercase(),
                keyword.trim().to_ascii_lowercase(),
                page,
                limit
            );
            if let Some(hit) = ctx.cache.get_cached_search(&cache_key) {
                return Ok(serde_json::to_value(hit).map_err(|e| e.to_string())?);
            }
            let res = ctx.music_engine.search(&source, &keyword, page, limit).await?;
            if !res.tracks.is_empty() {
                ctx.cache.put_cached_search(cache_key, res.clone());
            }
            Ok(serde_json::to_value(res).map_err(|e| e.to_string())?)
        }

        "music.charts" => {
            let source = opt_str_param(&params, "source").unwrap_or_else(|| "wy".to_string());
            let key = source.trim().to_ascii_lowercase();
            if let Some(hit) = ctx.cache.get_cached_charts(&key) {
                return Ok(serde_json::to_value(hit).map_err(|e| e.to_string())?);
            }
            let res = ctx.music_engine.get_charts(&source).await?;
            if !res.is_empty() {
                ctx.cache.put_cached_charts(&key, res.clone());
            }
            Ok(serde_json::to_value(res).map_err(|e| e.to_string())?)
        }

        "music.chart_tracks" => {
            let source = str_param(&params, "source");
            let chart_id = str_param(&params, "chartId");
            let page = u32_param(&params, "page", 1).max(1);
            let limit = u32_param(&params, "limit", 50).clamp(1, 100);
            let key = format!(
                "{}|{}|{}|{}",
                source.trim().to_ascii_lowercase(),
                chart_id,
                page,
                limit
            );
            if let Some(hit) = ctx.cache.get_cached_chart_tracks(&key) {
                return Ok(serde_json::to_value(hit).map_err(|e| e.to_string())?);
            }
            let res = ctx
                .music_engine
                .get_chart_tracks(&source, &chart_id, page, limit)
                .await?;
            if !res.tracks.is_empty() {
                ctx.cache.put_cached_chart_tracks(key, res.clone());
            }
            Ok(serde_json::to_value(res).map_err(|e| e.to_string())?)
        }

        "music.hot_playlists" => {
            let source = opt_str_param(&params, "source").unwrap_or_else(|| "wy".to_string());
            let page = u32_param(&params, "page", 1).max(1);
            let limit = u32_param(&params, "limit", 20).clamp(1, 60);
            let key = format!("{}|{}|{}", source.trim().to_ascii_lowercase(), page, limit);
            if let Some(hit) = ctx.cache.get_cached_hot_playlists(&key) {
                return Ok(serde_json::to_value(hit).map_err(|e| e.to_string())?);
            }
            let res = ctx
                .music_engine
                .get_hot_playlists(&source, page, limit)
                .await?;
            if !res.is_empty() {
                ctx.cache.put_cached_hot_playlists(key, res.clone());
            }
            Ok(serde_json::to_value(res).map_err(|e| e.to_string())?)
        }

        "music.playlist_tracks" => {
            let source = str_param(&params, "source");
            let playlist_id = str_param(&params, "playlistId");
            let key = format!("{}|{}", source.trim().to_ascii_lowercase(), playlist_id);
            if let Some(hit) = ctx.cache.get_cached_playlist_tracks(&key) {
                return Ok(serde_json::to_value(hit).map_err(|e| e.to_string())?);
            }
            let res = ctx
                .music_engine
                .get_playlist_tracks(&source, &playlist_id)
                .await?;
            if !res.tracks.is_empty() {
                ctx.cache.put_cached_playlist_tracks(key, res.clone());
            }
            Ok(serde_json::to_value(res).map_err(|e| e.to_string())?)
        }

        "track.lyric" => {
            let track = resolve_single_track_from_params(ctx, &params).await?;
            if let Some(cached) = ctx.cache.lookup_lyric(&track) {
                return Ok(serde_json::to_value(cached).map_err(|e| e.to_string())?);
            }
            let lyric = ctx.music_engine.get_lyric(&track).await?;
            if ctx.storage.get_settings().cache_enabled && !lyric.lyric.trim().is_empty() {
                let _ = ctx.cache.save_lyric(&track, &lyric);
            }
            Ok(serde_json::to_value(lyric).map_err(|e| e.to_string())?)
        }

        "track.fallback" => {
            let track = resolve_single_track_from_params(ctx, &params).await?;
            let candidates = ctx.music_engine.find_fallback_candidates(&track).await;
            Ok(json!({ "track": track, "candidates": candidates }))
        }

        "track.replace" => {
            let old_id = str_param(&params, "oldId");
            let old_source = str_param(&params, "oldSource");
            let new_track: Track = serde_json::from_value(
                params
                    .get("newTrack")
                    .cloned()
                    .ok_or_else(|| "Missing 'newTrack' parameter".to_string())?,
            )
            .map_err(|e| format!("Invalid 'newTrack' payload: {e}"))?;
            let lib = ctx
                .storage
                .replace_library_track(&old_id, &old_source, new_track)?;
            notify_library_updated(ctx, "track.replace");
            Ok(json!({
                "favoritesCount": lib.favorites.len(),
                "playlistsCount": lib.playlists.len(),
            }))
        }

        "backup.export" => {
            let scopes: BackupScopeSelection = params
                .get("scopes")
                .cloned()
                .map(serde_json::from_value)
                .transpose()
                .map_err(|e| format!("Invalid scopes: {e}"))?
                .unwrap_or_default();
            let include_credentials = bool_param(&params, "includeCredentials", false);
            let bundle = backup::build_bundle(
                &ctx.storage,
                &scopes,
                include_credentials,
            )?;
            Ok(serde_json::to_value(bundle).map_err(|e| e.to_string())?)
        }

        "backup.import" => {
            let bundle: BackupBundle = serde_json::from_value(
                params
                    .get("bundle")
                    .cloned()
                    .ok_or_else(|| "Missing 'bundle' parameter".to_string())?,
            )
            .map_err(|e| format!("Invalid 'bundle' payload: {e}"))?;
            let scopes: BackupScopeSelection = params
                .get("scopes")
                .cloned()
                .map(serde_json::from_value)
                .transpose()
                .map_err(|e| format!("Invalid scopes: {e}"))?
                .unwrap_or_default();
            let mode: BackupImportMode = params
                .get("mode")
                .cloned()
                .map(serde_json::from_value)
                .transpose()
                .map_err(|e| format!("Invalid mode: {e}"))?
                .unwrap_or_default();
            let preserve_credentials = bool_param(&params, "preserveCredentials", true);
            let summary = backup::apply_bundle(
                &ctx.storage,
                &bundle,
                &scopes,
                mode,
                preserve_credentials,
            )?;
            notify_library_updated(ctx, "backup.import");
            Ok(serde_json::to_value(summary).map_err(|e| e.to_string())?)
        }

        "player.status" => {
            let Some(ref status_lock) = ctx.player_status else {
                return Err("Player status is only available while Aria GUI is running".to_string());
            };
            let status = status_lock
                .read()
                .map_err(|e| e.to_string())?
                .clone();
            Ok(serde_json::to_value(status).map_err(|e| e.to_string())?)
        }

        "player.control" => {
            let Some(ref emit) = ctx.emitter else {
                return Err("Player control is only available while Aria GUI is running".to_string());
            };
            let action = str_param(&params, "action");
            let mut payload = json!({ "action": action });
            if let Some(playlist_ref) = opt_str_param(&params, "playlist") {
                let pl = ctx.storage.resolve_playlist(&playlist_ref)?;
                if let Some(obj) = payload.as_object_mut() {
                    obj.insert("playlistId".to_string(), Value::String(pl.id));
                    obj.insert("playlistName".to_string(), Value::String(pl.name));
                }
            }
            if let Some(idx) = usize_param(&params, "index") {
                if let Some(obj) = payload.as_object_mut() {
                    obj.insert("index".to_string(), Value::from(idx));
                }
            }
            emit("player-control", payload.clone());
            Ok(json!({ "dispatched": true, "control": payload }))
        }

        "window.focus" => {
            if let Some(ref emit) = ctx.emitter {
                emit("window-focus", json!({}));
                Ok(json!({ "focused": true }))
            } else {
                Ok(json!({ "focused": false }))
            }
        }

        _ => Err(format!("Unknown RPC method: {method}")),
    }
}
