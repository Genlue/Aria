use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use aria_core::backup;
use aria_core::cache::CacheManager;
use aria_core::ipc::{connect_if_running, dispatch_action, ActionContext, IpcClient};
use aria_core::local_music;
use aria_core::models::{
    BackupBundle, BackupImportMode, BackupScopeSelection, LibrarySummary, Track,
};
use aria_core::sources::MusicEngine;
use aria_core::storage::Storage;
use clap::{Args, Parser, Subcommand, ValueEnum};
use serde_json::{json, Value};

#[derive(Parser, Debug)]
#[command(
    name = "aria-cli",
    version,
    about = "Aria CLI — AI-friendly command-line interface for managing Aria playlists, favorites, local music, and playback."
)]
struct Cli {
    /// Output machine-readable JSON (recommended for AI agents and scripts)
    #[arg(long, global = true)]
    json: bool,

    /// Minify JSON output (single line, saves tokens)
    #[arg(long, global = true)]
    compact: bool,

    /// Comma-separated Track fields to retain (e.g. source,id,name,artist,album,durationMs)
    #[arg(long, global = true)]
    fields: Option<String>,

    /// Strip heavy fields (extra, coverUrl, qualities) from Track objects
    #[arg(long, global = true)]
    compact_tracks: bool,

    /// Force offline direct disk mode (do not connect to running Aria GUI)
    #[arg(long, global = true, conflicts_with = "online")]
    offline: bool,

    /// Require connecting to a running Aria GUI instance via local IPC
    #[arg(long, global = true)]
    online: bool,

    /// Override Aria data directory (offline mode only; defaults to %APPDATA%\\Aria)
    #[arg(long, global = true)]
    data_dir: Option<PathBuf>,

    /// Preview mutations without persisting changes
    #[arg(long, global = true)]
    dry_run: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Show CLI connection mode (online IPC vs offline), data directory, and library counts
    Status,
    /// Show concise library overview (favorites, playlists, history, local folders, sources)
    Summary,
    /// Search across favorites, playlists, history, and local tracks
    Library {
        #[command(subcommand)]
        action: LibraryCmd,
    },
    /// Manage "My Favorites" (我喜欢的音乐)
    Favorites {
        #[command(subcommand)]
        action: FavoritesCmd,
    },
    /// Manage user playlists (create, rename, delete, batch add/remove, dedup, sort, copy/move, export/import)
    Playlist {
        #[command(subcommand)]
        action: PlaylistCmd,
    },
    /// View or clear playback history
    History {
        #[command(subcommand)]
        action: HistoryCmd,
    },
    /// List or scan local music folders (includes ID3/FLAC genre/year tags when available)
    Local {
        #[command(subcommand)]
        action: LocalCmd,
    },
    /// Search online music platforms (wy/tx/kg/kw/all), charts, and hot playlists
    Music {
        #[command(subcommand)]
        action: MusicCmd,
    },
    /// Inspect lyrics, find cross-platform fallback candidates, or replace unavailable tracks
    Track {
        #[command(subcommand)]
        action: TrackCmd,
    },
    /// Export or import Aria backup bundles (sources, settings, playlists, favorites)
    Backup {
        #[command(subcommand)]
        action: BackupCmd,
    },
    /// Inspect or control the running Aria GUI player (requires online mode)
    Player {
        #[command(subcommand)]
        action: PlayerCmd,
    },
    /// Print machine-readable CLI & JSON schema documentation for AI agents
    Schema,
}

#[derive(Subcommand, Debug)]
enum LibraryCmd {
    /// Search tracks across library collections
    Search {
        /// Search keyword (matches name, artist, album, or source:id)
        query: String,
        /// Scope to search: all, favorites, playlists, history, local
        #[arg(long, default_value = "all")]
        scope: String,
        #[arg(long)]
        limit: Option<usize>,
        #[arg(long, default_value_t = 0)]
        offset: usize,
    },
}

#[derive(Subcommand, Debug)]
enum FavoritesCmd {
    /// List favorite tracks
    List {
        #[arg(long, default_value = "")]
        query: String,
        #[arg(long)]
        limit: Option<usize>,
        #[arg(long, default_value_t = 0)]
        offset: usize,
    },
    /// Add one or more tracks to favorites (idempotent)
    Add(TrackInputArgs),
    /// Remove tracks from favorites by source:id or id
    Remove(RefInputArgs),
}

#[derive(Subcommand, Debug)]
enum PlaylistCmd {
    /// List all user playlists
    List,
    /// Show details and tracks of a playlist (by ID or name)
    Show {
        /// Playlist ID or name
        playlist: String,
        #[arg(long, default_value = "")]
        query: String,
        #[arg(long)]
        limit: Option<usize>,
        #[arg(long, default_value_t = 0)]
        offset: usize,
    },
    /// Create a new playlist
    Create { name: String },
    /// Rename an existing playlist
    Rename { playlist: String, new_name: String },
    /// Delete a playlist
    Delete {
        playlist: String,
        #[arg(long)]
        yes: bool,
    },
    /// Batch add tracks to a playlist (deduplicated automatically)
    Add {
        playlist: String,
        #[command(flatten)]
        input: TrackInputArgs,
    },
    /// Batch remove tracks from a playlist
    Remove {
        playlist: String,
        #[command(flatten)]
        input: RefInputArgs,
    },
    /// Remove all tracks from a playlist
    Clear {
        playlist: String,
        #[arg(long)]
        yes: bool,
    },
    /// Deduplicate tracks inside a playlist (by source:id)
    Dedup { playlist: String },
    /// Sort tracks inside a playlist
    Sort {
        playlist: String,
        #[arg(long, default_value = "name")]
        by: String,
        #[arg(long)]
        desc: bool,
    },
    /// Copy tracks between favorites/history/playlists
    Copy {
        /// Source collection ('favorites', 'history', or playlist ID/name)
        from: String,
        /// Destination collection ('favorites', or playlist ID/name)
        to: String,
        #[arg(long = "track")]
        tracks: Vec<String>,
        #[arg(long)]
        from_stdin: bool,
        #[arg(long)]
        all: bool,
    },
    /// Move tracks between favorites/history/playlists
    Move {
        /// Source collection ('favorites', 'history', or playlist ID/name)
        from: String,
        /// Destination collection ('favorites', or playlist ID/name)
        to: String,
        #[arg(long = "track")]
        tracks: Vec<String>,
        #[arg(long)]
        from_stdin: bool,
        #[arg(long)]
        all: bool,
    },
    /// Export a playlist to JSON, M3U8, or plain text
    Export {
        playlist: String,
        #[arg(long, value_enum, default_value_t = PlaylistExportFormat::Json)]
        format: PlaylistExportFormat,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Import a playlist from JSON or M3U8 file (use '-' for stdin)
    Import {
        file: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long, value_enum, default_value_t = PlaylistImportFormat::Auto)]
        format: PlaylistImportFormat,
    },
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, ValueEnum)]
enum PlaylistExportFormat {
    Json,
    M3u8,
    Txt,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, ValueEnum)]
enum PlaylistImportFormat {
    Auto,
    Json,
    M3u8,
}

#[derive(Subcommand, Debug)]
enum HistoryCmd {
    /// List recently played tracks
    List {
        #[arg(long)]
        limit: Option<usize>,
        #[arg(long, default_value_t = 0)]
        offset: usize,
    },
    /// Clear playback history
    Clear {
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Subcommand, Debug)]
enum LocalCmd {
    /// List indexed local audio tracks
    List {
        #[arg(long, default_value = "")]
        query: String,
        #[arg(long)]
        limit: Option<usize>,
        #[arg(long, default_value_t = 0)]
        offset: usize,
    },
    /// Scan a local folder and add it to Aria's local folders
    Scan { folder: String },
}

#[derive(Subcommand, Debug)]
enum MusicCmd {
    /// Search songs across online platforms
    Search {
        keyword: String,
        #[arg(long, default_value = "all")]
        source: String,
        #[arg(long, default_value_t = 1)]
        page: u32,
        #[arg(long, default_value_t = 20)]
        limit: u32,
    },
    /// List charts/leaderboards for a platform
    Charts {
        #[arg(long, default_value = "wy")]
        source: String,
    },
    /// Get tracks from a specific chart
    ChartTracks {
        source: String,
        chart_id: String,
        #[arg(long, default_value_t = 1)]
        page: u32,
        #[arg(long, default_value_t = 50)]
        limit: u32,
    },
    /// List hot/recommended online playlists
    HotPlaylists {
        #[arg(long, default_value = "wy")]
        source: String,
        #[arg(long, default_value_t = 1)]
        page: u32,
        #[arg(long, default_value_t = 20)]
        limit: u32,
    },
    /// Get tracks inside an online playlist
    PlaylistTracks { source: String, playlist_id: String },
}

#[derive(Subcommand, Debug)]
enum TrackCmd {
    /// Fetch lyrics (LRC + translation) for a track
    Lyric {
        /// Track reference (source:id, id, or JSON object)
        track: String,
        #[arg(long, default_value = "")]
        name: String,
        #[arg(long, default_value = "")]
        artist: String,
    },
    /// Find cross-platform fallback candidates for a track
    Fallback {
        /// Track reference (source:id, id, or JSON object)
        track: String,
        #[arg(long, default_value = "")]
        name: String,
        #[arg(long, default_value = "")]
        artist: String,
    },
    /// Replace an existing track across favorites and all playlists
    Replace {
        /// Old track reference (source:id)
        old_ref: String,
        /// Replacement Track JSON string
        #[arg(long)]
        with_json: Option<String>,
        #[arg(long)]
        from_stdin: bool,
    },
}

#[derive(Subcommand, Debug)]
enum BackupCmd {
    /// Export Aria backup bundle (JSON)
    Export {
        #[arg(long)]
        out: Option<PathBuf>,
        #[arg(long)]
        sources: bool,
        #[arg(long)]
        settings: bool,
        #[arg(long)]
        playlists: bool,
        #[arg(long)]
        quick_playlists: bool,
        #[arg(long)]
        favorites: bool,
        #[arg(long)]
        all: bool,
        #[arg(long)]
        include_credentials: bool,
    },
    /// Import Aria backup bundle from file (or '-' for stdin)
    Import {
        file: String,
        #[arg(long, value_enum, default_value_t = ImportModeArg::Merge)]
        mode: ImportModeArg,
        #[arg(long)]
        sources: bool,
        #[arg(long)]
        settings: bool,
        #[arg(long)]
        playlists: bool,
        #[arg(long)]
        quick_playlists: bool,
        #[arg(long)]
        favorites: bool,
        #[arg(long)]
        all: bool,
        #[arg(long, default_value_t = true)]
        preserve_credentials: bool,
    },
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, ValueEnum)]
enum ImportModeArg {
    Merge,
    Replace,
}

#[derive(Subcommand, Debug)]
enum PlayerCmd {
    /// Show currently playing track, position, queue length, and play mode
    Status,
    /// Start/resume playback
    Play,
    /// Pause playback
    Pause,
    /// Toggle play/pause
    Toggle,
    /// Skip to next track
    Next,
    /// Go to previous track
    Prev,
    /// Play a user playlist by ID or name
    PlayPlaylist {
        playlist: String,
        #[arg(long, default_value_t = 0)]
        index: usize,
    },
}

#[derive(Args, Debug)]
struct TrackInputArgs {
    /// Track JSON object or source:id reference (repeatable)
    #[arg(long = "track")]
    tracks: Vec<String>,
    /// Read tracks JSON array, {tracks:[...]}, or source:id lines from stdin
    #[arg(long)]
    from_stdin: bool,
}

#[derive(Args, Debug)]
struct RefInputArgs {
    /// Track source:id or id (repeatable)
    #[arg(long = "track")]
    refs: Vec<String>,
    /// Read source:id lines or Track JSON from stdin
    #[arg(long)]
    from_stdin: bool,
}

enum Backend {
    Online(IpcClient, PathBuf),
    Offline(ActionContext, PathBuf),
}

impl Backend {
    fn mode_name(&self) -> &'static str {
        match self {
            Backend::Online(_, _) => "online",
            Backend::Offline(_, _) => "offline",
        }
    }

    fn data_dir(&self) -> &Path {
        match self {
            Backend::Online(_, p) | Backend::Offline(_, p) => p.as_path(),
        }
    }

    async fn call(&self, method: &str, params: Value) -> Result<Value, String> {
        match self {
            Backend::Online(client, _) => client.call(method, params).await,
            Backend::Offline(ctx, _) => dispatch_action(ctx, method, params).await,
        }
    }
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    let json_mode = cli.json;
    let compact = cli.compact;

    match run(cli).await {
        Ok(output) => {
            print_output(&output, json_mode, compact);
        }
        Err(err) => {
            if json_mode {
                let payload = json!({ "ok": false, "error": err });
                let serialized = if compact {
                    serde_json::to_string(&payload).unwrap_or_else(|_| "{\"ok\":false}".to_string())
                } else {
                    serde_json::to_string_pretty(&payload)
                        .unwrap_or_else(|_| "{\"ok\":false}".to_string())
                };
                eprintln!("{serialized}");
            } else {
                eprintln!("Error: {err}");
            }
            std::process::exit(1);
        }
    }
}

enum CliOutput {
    Json(Value),
    RawText(String),
}

fn print_output(out: &CliOutput, json_mode: bool, compact: bool) {
    match out {
        CliOutput::RawText(s) if !json_mode => {
            println!("{s}");
        }
        CliOutput::RawText(s) => {
            let val = json!({ "ok": true, "text": s });
            println!(
                "{}",
                if compact {
                    serde_json::to_string(&val).unwrap()
                } else {
                    serde_json::to_string_pretty(&val).unwrap()
                }
            );
        }
        CliOutput::Json(val) => {
            if json_mode {
                let s = if compact {
                    serde_json::to_string(val).unwrap()
                } else {
                    serde_json::to_string_pretty(val).unwrap()
                };
                println!("{s}");
            } else {
                println!("{}", format_human_readable(val));
            }
        }
    }
}

async fn init_backend(cli: &Cli) -> Result<Backend, String> {
    let base_dir = cli
        .data_dir
        .clone()
        .unwrap_or_else(Storage::default_base_dir);

    if !cli.offline {
        if cli.data_dir.is_some() && !cli.online {
            // Custom data dir without --online uses offline storage directly
        } else if let Some(client) = connect_if_running(&base_dir).await {
            return Ok(Backend::Online(client, base_dir));
        } else if cli.online {
            return Err(format!(
                "Aria GUI is not running (no active IPC endpoint found in {})",
                base_dir.join("ipc.json").display()
            ));
        }
    }

    let storage = Storage::new_in_dir(base_dir.clone())?;
    // Follow the user-chosen cache location so the CLI sees the same cache as the GUI.
    let custom_cache_root = storage.get_settings().cache_dir.trim().to_string();
    let cache = if custom_cache_root.is_empty() {
        CacheManager::new(&base_dir)
    } else {
        CacheManager::new(Path::new(&custom_cache_root))
    }
    .or_else(|_| CacheManager::new(&base_dir))?;
    cache.set_protected_library_keys(storage.protected_library_track_keys());
    let music_engine = MusicEngine::new()?;
    let ctx = ActionContext {
        storage,
        cache,
        music_engine,
        player_status: None,
        emitter: None,
    };
    Ok(Backend::Offline(ctx, base_dir))
}

async fn run(cli: Cli) -> Result<CliOutput, String> {
    if matches!(cli.command, Commands::Schema) {
        return Ok(CliOutput::Json(build_schema_json()));
    }

    let backend = init_backend(&cli).await?;
    let field_filter = resolve_field_filter(&cli);

    let mut result = match &cli.command {
        Commands::Status => {
            let summary_val = backend.call("summary", json!({})).await?;
            let summary: LibrarySummary =
                serde_json::from_value(summary_val).map_err(|e| e.to_string())?;
            let ipc_info = match &backend {
                Backend::Online(c, _) => Some(json!({
                    "pid": c.info().pid,
                    "port": c.info().port,
                    "version": c.info().version,
                })),
                Backend::Offline(_, _) => None,
            };
            json!({
                "mode": backend.mode_name(),
                "dataDir": backend.data_dir().to_string_lossy(),
                "ipc": ipc_info,
                "summary": summary,
            })
        }

        Commands::Summary => backend.call("summary", json!({})).await?,

        Commands::Library { action } => match action {
            LibraryCmd::Search {
                query,
                scope,
                limit,
                offset,
            } => {
                backend
                    .call(
                        "library.search",
                        json!({
                            "query": query,
                            "scope": scope,
                            "limit": limit,
                            "offset": offset,
                        }),
                    )
                    .await?
            }
        },

        Commands::Favorites { action } => match action {
            FavoritesCmd::List {
                query,
                limit,
                offset,
            } => {
                backend
                    .call(
                        "favorites.list",
                        json!({ "query": query, "limit": limit, "offset": offset }),
                    )
                    .await?
            }
            FavoritesCmd::Add(input) => {
                let (tracks, refs) = parse_track_inputs(&input.tracks, input.from_stdin)?;
                backend
                    .call(
                        "favorites.add",
                        json!({
                            "tracks": tracks,
                            "refs": refs,
                            "dryRun": cli.dry_run,
                        }),
                    )
                    .await?
            }
            FavoritesCmd::Remove(input) => {
                let refs = parse_ref_inputs(&input.refs, input.from_stdin)?;
                backend
                    .call(
                        "favorites.remove",
                        json!({ "refs": refs, "dryRun": cli.dry_run }),
                    )
                    .await?
            }
        },

        Commands::Playlist { action } => match action {
            PlaylistCmd::List => backend.call("playlist.list", json!({})).await?,
            PlaylistCmd::Show {
                playlist,
                query,
                limit,
                offset,
            } => {
                backend
                    .call(
                        "playlist.show",
                        json!({
                            "playlist": playlist,
                            "query": query,
                            "limit": limit,
                            "offset": offset,
                        }),
                    )
                    .await?
            }
            PlaylistCmd::Create { name } => {
                backend
                    .call(
                        "playlist.create",
                        json!({ "name": name, "dryRun": cli.dry_run }),
                    )
                    .await?
            }
            PlaylistCmd::Rename { playlist, new_name } => {
                backend
                    .call(
                        "playlist.rename",
                        json!({
                            "playlist": playlist,
                            "name": new_name,
                            "dryRun": cli.dry_run,
                        }),
                    )
                    .await?
            }
            PlaylistCmd::Delete { playlist, yes } => {
                if !cli.dry_run && !yes {
                    return Err(
                        "Refusing to delete playlist without --yes (or use --dry-run to preview)"
                            .to_string(),
                    );
                }
                backend
                    .call(
                        "playlist.delete",
                        json!({ "playlist": playlist, "dryRun": cli.dry_run }),
                    )
                    .await?
            }
            PlaylistCmd::Add { playlist, input } => {
                let (tracks, refs) = parse_track_inputs(&input.tracks, input.from_stdin)?;
                backend
                    .call(
                        "playlist.add",
                        json!({
                            "playlist": playlist,
                            "tracks": tracks,
                            "refs": refs,
                            "dryRun": cli.dry_run,
                        }),
                    )
                    .await?
            }
            PlaylistCmd::Remove { playlist, input } => {
                let refs = parse_ref_inputs(&input.refs, input.from_stdin)?;
                backend
                    .call(
                        "playlist.remove",
                        json!({
                            "playlist": playlist,
                            "refs": refs,
                            "dryRun": cli.dry_run,
                        }),
                    )
                    .await?
            }
            PlaylistCmd::Clear { playlist, yes } => {
                if !cli.dry_run && !yes {
                    return Err(
                        "Refusing to clear playlist without --yes (or use --dry-run to preview)"
                            .to_string(),
                    );
                }
                backend
                    .call(
                        "playlist.clear",
                        json!({ "playlist": playlist, "dryRun": cli.dry_run }),
                    )
                    .await?
            }
            PlaylistCmd::Dedup { playlist } => {
                backend
                    .call(
                        "playlist.dedup",
                        json!({ "playlist": playlist, "dryRun": cli.dry_run }),
                    )
                    .await?
            }
            PlaylistCmd::Sort { playlist, by, desc } => {
                backend
                    .call(
                        "playlist.sort",
                        json!({
                            "playlist": playlist,
                            "by": by,
                            "desc": desc,
                            "dryRun": cli.dry_run,
                        }),
                    )
                    .await?
            }
            PlaylistCmd::Copy {
                from,
                to,
                tracks,
                from_stdin,
                all,
            } => {
                let refs = if *all {
                    Vec::new()
                } else {
                    parse_ref_inputs(tracks, *from_stdin)?
                };
                backend
                    .call(
                        "playlist.copy",
                        json!({
                            "from": from,
                            "to": to,
                            "refs": refs,
                            "all": all,
                            "dryRun": cli.dry_run,
                        }),
                    )
                    .await?
            }
            PlaylistCmd::Move {
                from,
                to,
                tracks,
                from_stdin,
                all,
            } => {
                let refs = if *all {
                    Vec::new()
                } else {
                    parse_ref_inputs(tracks, *from_stdin)?
                };
                backend
                    .call(
                        "playlist.move",
                        json!({
                            "from": from,
                            "to": to,
                            "refs": refs,
                            "all": all,
                            "dryRun": cli.dry_run,
                        }),
                    )
                    .await?
            }
            PlaylistCmd::Export {
                playlist,
                format,
                out,
            } => {
                let detail = backend
                    .call("playlist.show", json!({ "playlist": playlist }))
                    .await?;
                let pl_name = detail["name"].as_str().unwrap_or("Playlist").to_string();
                let tracks: Vec<Track> =
                    serde_json::from_value(detail["tracks"].clone()).map_err(|e| e.to_string())?;
                let rendered = match format {
                    PlaylistExportFormat::Json => {
                        serde_json::to_string_pretty(&detail).map_err(|e| e.to_string())?
                    }
                    PlaylistExportFormat::M3u8 => render_m3u8(&pl_name, &tracks),
                    PlaylistExportFormat::Txt => render_txt(&tracks),
                };
                if let Some(path) = out {
                    fs::write(path, rendered.as_bytes())
                        .map_err(|e| format!("Failed writing {}: {e}", path.display()))?;
                    json!({
                        "exported": true,
                        "playlist": pl_name,
                        "trackCount": tracks.len(),
                        "path": path.to_string_lossy(),
                    })
                } else {
                    return Ok(CliOutput::RawText(rendered));
                }
            }
            PlaylistCmd::Import { file, name, format } => {
                let content = read_file_or_stdin(file)?;
                let (inferred_name, tracks) = parse_imported_playlist(&content, *format)?;
                let target_name = name
                    .clone()
                    .or(inferred_name)
                    .or_else(|| {
                        if file == "-" {
                            None
                        } else {
                            Path::new(file)
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .map(|s| s.to_string())
                        }
                    })
                    .unwrap_or_else(|| "Imported Playlist".to_string());

                if cli.dry_run {
                    json!({
                        "dryRun": true,
                        "name": target_name,
                        "trackCount": tracks.len(),
                    })
                } else {
                    let created = backend
                        .call("playlist.create", json!({ "name": target_name }))
                        .await?;
                    let pid = created["id"]
                        .as_str()
                        .ok_or_else(|| "Failed to read created playlist ID".to_string())?
                        .to_string();
                    backend
                        .call(
                            "playlist.add",
                            json!({ "playlist": pid, "tracks": tracks }),
                        )
                        .await?
                }
            }
        },

        Commands::History { action } => match action {
            HistoryCmd::List { limit, offset } => {
                backend
                    .call(
                        "history.list",
                        json!({ "limit": limit, "offset": offset }),
                    )
                    .await?
            }
            HistoryCmd::Clear { yes } => {
                if !cli.dry_run && !yes {
                    return Err(
                        "Refusing to clear history without --yes (or use --dry-run to preview)"
                            .to_string(),
                    );
                }
                backend
                    .call("history.clear", json!({ "dryRun": cli.dry_run }))
                    .await?
            }
        },

        Commands::Local { action } => match action {
            LocalCmd::List {
                query,
                limit,
                offset,
            } => {
                backend
                    .call(
                        "local.list",
                        json!({ "query": query, "limit": limit, "offset": offset }),
                    )
                    .await?
            }
            LocalCmd::Scan { folder } => {
                backend
                    .call("local.scan", json!({ "folder": folder }))
                    .await?
            }
        },

        Commands::Music { action } => match action {
            MusicCmd::Search {
                keyword,
                source,
                page,
                limit,
            } => {
                backend
                    .call(
                        "music.search",
                        json!({
                            "keyword": keyword,
                            "source": source,
                            "page": page,
                            "limit": limit,
                        }),
                    )
                    .await?
            }
            MusicCmd::Charts { source } => {
                backend
                    .call("music.charts", json!({ "source": source }))
                    .await?
            }
            MusicCmd::ChartTracks {
                source,
                chart_id,
                page,
                limit,
            } => {
                backend
                    .call(
                        "music.chart_tracks",
                        json!({
                            "source": source,
                            "chartId": chart_id,
                            "page": page,
                            "limit": limit,
                        }),
                    )
                    .await?
            }
            MusicCmd::HotPlaylists {
                source,
                page,
                limit,
            } => {
                backend
                    .call(
                        "music.hot_playlists",
                        json!({ "source": source, "page": page, "limit": limit }),
                    )
                    .await?
            }
            MusicCmd::PlaylistTracks {
                source,
                playlist_id,
            } => {
                backend
                    .call(
                        "music.playlist_tracks",
                        json!({ "source": source, "playlistId": playlist_id }),
                    )
                    .await?
            }
        },

        Commands::Track { action } => match action {
            TrackCmd::Lyric {
                track,
                name,
                artist,
            } => {
                let params = build_single_track_params(track, name, artist)?;
                backend.call("track.lyric", params).await?
            }
            TrackCmd::Fallback {
                track,
                name,
                artist,
            } => {
                let params = build_single_track_params(track, name, artist)?;
                backend.call("track.fallback", params).await?
            }
            TrackCmd::Replace {
                old_ref,
                with_json,
                from_stdin,
            } => {
                let (old_source, old_id) = old_ref.split_once(':').ok_or_else(|| {
                    "old_ref must be formatted as '<source>:<id>'".to_string()
                })?;
                let raw_new = if *from_stdin {
                    read_stdin_all()?
                } else {
                    with_json
                        .clone()
                        .ok_or_else(|| "Provide --with-json or --from-stdin".to_string())?
                };
                let new_track: Track = serde_json::from_str(raw_new.trim())
                    .map_err(|e| format!("Invalid replacement Track JSON: {e}"))?;
                if cli.dry_run {
                    json!({
                        "dryRun": true,
                        "oldSource": old_source,
                        "oldId": old_id,
                        "newTrack": new_track,
                    })
                } else {
                    backend
                        .call(
                            "track.replace",
                            json!({
                                "oldSource": old_source.trim(),
                                "oldId": old_id.trim(),
                                "newTrack": new_track,
                            }),
                        )
                        .await?
                }
            }
        },

        Commands::Backup { action } => match action {
            BackupCmd::Export {
                out,
                sources,
                settings,
                playlists,
                quick_playlists,
                favorites,
                all,
                include_credentials,
            } => {
                let scopes = resolve_backup_scopes(*all, *sources, *settings, *playlists, *quick_playlists, *favorites);
                let bundle_val = backend
                    .call(
                        "backup.export",
                        json!({
                            "scopes": scopes,
                            "includeCredentials": include_credentials,
                        }),
                    )
                    .await?;
                if let Some(path) = out {
                    let pretty =
                        serde_json::to_string_pretty(&bundle_val).map_err(|e| e.to_string())?;
                    if let Some(parent) = path.parent() {
                        if !parent.as_os_str().is_empty() {
                            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                        }
                    }
                    fs::write(path, pretty.as_bytes())
                        .map_err(|e| format!("Failed writing {}: {e}", path.display()))?;
                    json!({
                        "exported": true,
                        "path": path.to_string_lossy(),
                        "scopes": bundle_val["scopes"],
                    })
                } else {
                    bundle_val
                }
            }
            BackupCmd::Import {
                file,
                mode,
                sources,
                settings,
                playlists,
                quick_playlists,
                favorites,
                all,
                preserve_credentials,
            } => {
                let raw = read_file_or_stdin(file)?;
                let bundle = backup::parse_bundle(&raw)?;
                let scopes = resolve_backup_scopes(*all, *sources, *settings, *playlists, *quick_playlists, *favorites);
                let mode_val = match mode {
                    ImportModeArg::Merge => BackupImportMode::Merge,
                    ImportModeArg::Replace => BackupImportMode::Replace,
                };
                if cli.dry_run {
                    let inspect = backup::inspect_bundle(&bundle);
                    json!({ "dryRun": true, "inspect": inspect, "scopes": scopes, "mode": mode_val })
                } else {
                    backend
                        .call(
                            "backup.import",
                            json!({
                                "bundle": bundle,
                                "scopes": scopes,
                                "mode": mode_val,
                                "preserveCredentials": preserve_credentials,
                            }),
                        )
                        .await?
                }
            }
        },

        Commands::Player { action } => match action {
            PlayerCmd::Status => backend.call("player.status", json!({})).await?,
            PlayerCmd::Play => {
                backend
                    .call("player.control", json!({ "action": "play" }))
                    .await?
            }
            PlayerCmd::Pause => {
                backend
                    .call("player.control", json!({ "action": "pause" }))
                    .await?
            }
            PlayerCmd::Toggle => {
                backend
                    .call("player.control", json!({ "action": "toggle" }))
                    .await?
            }
            PlayerCmd::Next => {
                backend
                    .call("player.control", json!({ "action": "next" }))
                    .await?
            }
            PlayerCmd::Prev => {
                backend
                    .call("player.control", json!({ "action": "prev" }))
                    .await?
            }
            PlayerCmd::PlayPlaylist { playlist, index } => {
                backend
                    .call(
                        "player.control",
                        json!({
                            "action": "play_playlist",
                            "playlist": playlist,
                            "index": index,
                        }),
                    )
                    .await?
            }
        },

        Commands::Schema => unreachable!(),
    };

    if let Some(ref fields) = field_filter {
        project_tracks_in_value(&mut result, fields);
    }

    Ok(CliOutput::Json(result))
}

fn resolve_backup_scopes(
    all: bool,
    sources: bool,
    settings: bool,
    playlists: bool,
    quick_playlists: bool,
    favorites: bool,
) -> BackupScopeSelection {
    if all || (!sources && !settings && !playlists && !quick_playlists && !favorites) {
        BackupScopeSelection::default()
    } else {
        BackupScopeSelection {
            sources,
            settings,
            playlists,
            quick_playlists,
            favorites,
        }
    }
}

fn resolve_field_filter(cli: &Cli) -> Option<Vec<String>> {
    if let Some(ref f) = cli.fields {
        let list: Vec<String> = f
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if !list.is_empty() {
            return Some(list);
        }
    }
    if cli.compact_tracks {
        return Some(vec![
            "id".to_string(),
            "source".to_string(),
            "name".to_string(),
            "artist".to_string(),
            "album".to_string(),
            "durationMs".to_string(),
        ]);
    }
    None
}

fn project_tracks_in_value(val: &mut Value, fields: &[String]) {
    match val {
        Value::Object(map) => {
            if map.contains_key("id") && map.contains_key("source") && map.contains_key("name") {
                map.retain(|k, _| fields.iter().any(|f| f == k));
                return;
            }
            for v in map.values_mut() {
                project_tracks_in_value(v, fields);
            }
        }
        Value::Array(arr) => {
            for item in arr.iter_mut() {
                project_tracks_in_value(item, fields);
            }
        }
        _ => {}
    }
}

fn build_single_track_params(raw: &str, name: &str, artist: &str) -> Result<Value, String> {
    let trimmed = raw.trim();
    if trimmed.starts_with('{') {
        let t: Track =
            serde_json::from_str(trimmed).map_err(|e| format!("Invalid Track JSON: {e}"))?;
        Ok(json!({ "track": t }))
    } else {
        Ok(json!({ "ref": trimmed, "name": name, "artist": artist }))
    }
}

fn read_stdin_all() -> Result<String, String> {
    let mut buf = String::new();
    std::io::stdin()
        .read_to_string(&mut buf)
        .map_err(|e| format!("Failed reading stdin: {e}"))?;
    Ok(buf)
}

fn read_file_or_stdin(file: &str) -> Result<String, String> {
    if file.trim() == "-" {
        read_stdin_all()
    } else {
        fs::read_to_string(file).map_err(|e| format!("Failed reading {file}: {e}"))
    }
}

fn parse_track_inputs(args: &[String], from_stdin: bool) -> Result<(Vec<Track>, Vec<String>), String> {
    let mut tracks = Vec::new();
    let mut refs = Vec::new();

    for item in args {
        let trimmed = item.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with('{') {
            let t: Track =
                serde_json::from_str(trimmed).map_err(|e| format!("Invalid Track JSON: {e}"))?;
            tracks.push(t);
        } else if trimmed.starts_with('[') {
            let arr: Vec<Track> = serde_json::from_str(trimmed)
                .map_err(|e| format!("Invalid Track JSON array: {e}"))?;
            tracks.extend(arr);
        } else {
            refs.push(trimmed.to_string());
        }
    }

    if from_stdin {
        let raw = read_stdin_all()?;
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            if let Ok(arr) = serde_json::from_str::<Vec<Track>>(trimmed) {
                tracks.extend(arr);
            } else if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
                if let Some(arr_val) = val.get("tracks") {
                    let arr: Vec<Track> = serde_json::from_value(arr_val.clone())
                        .map_err(|e| format!("Invalid 'tracks' array from stdin: {e}"))?;
                    tracks.extend(arr);
                } else if let Ok(single) = serde_json::from_value::<Track>(val.clone()) {
                    tracks.push(single);
                } else if let Ok(str_arr) = serde_json::from_value::<Vec<String>>(val) {
                    refs.extend(str_arr);
                } else {
                    return Err("Unsupported JSON structure on stdin".to_string());
                }
            } else {
                for line in trimmed.lines() {
                    let l = line.trim();
                    if l.is_empty() || l.starts_with('#') {
                        continue;
                    }
                    if l.starts_with('{') {
                        let t: Track = serde_json::from_str(l)
                            .map_err(|e| format!("Invalid JSONL Track line: {e}"))?;
                        tracks.push(t);
                    } else {
                        refs.push(l.to_string());
                    }
                }
            }
        }
    }

    if tracks.is_empty() && refs.is_empty() {
        return Err("No tracks provided (pass --track or --from-stdin)".to_string());
    }
    Ok((tracks, refs))
}

fn parse_ref_inputs(args: &[String], from_stdin: bool) -> Result<Vec<String>, String> {
    let mut refs: Vec<String> = args
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    if from_stdin {
        let raw = read_stdin_all()?;
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            if let Ok(arr) = serde_json::from_str::<Vec<Track>>(trimmed) {
                refs.extend(arr.into_iter().map(|t| format!("{}:{}", t.source, t.id)));
            } else if let Ok(arr) = serde_json::from_str::<Vec<String>>(trimmed) {
                refs.extend(arr);
            } else if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
                if let Some(arr_val) = val.get("tracks") {
                    let arr: Vec<Track> = serde_json::from_value(arr_val.clone())
                        .map_err(|e| format!("Invalid 'tracks' array from stdin: {e}"))?;
                    refs.extend(arr.into_iter().map(|t| format!("{}:{}", t.source, t.id)));
                } else if let Ok(single) = serde_json::from_value::<Track>(val) {
                    refs.push(format!("{}:{}", single.source, single.id));
                }
            } else {
                for line in trimmed.lines() {
                    let l = line.trim();
                    if l.is_empty() || l.starts_with('#') {
                        continue;
                    }
                    if l.starts_with('{') {
                        let t: Track = serde_json::from_str(l)
                            .map_err(|e| format!("Invalid JSONL Track line: {e}"))?;
                        refs.push(format!("{}:{}", t.source, t.id));
                    } else {
                        refs.push(l.to_string());
                    }
                }
            }
        }
    }

    if refs.is_empty() {
        return Err("No track references provided (pass --track or --from-stdin)".to_string());
    }
    Ok(refs)
}

fn render_m3u8(playlist_name: &str, tracks: &[Track]) -> String {
    let mut out = String::from("#EXTM3U\n");
    out.push_str(&format!("#PLAYLIST:{playlist_name}\n"));
    for t in tracks {
        let secs = (t.duration_ms / 1000) as i64;
        out.push_str(&format!("#EXTINF:{secs},{} - {}\n", t.artist, t.name));
        if let Ok(json_line) = serde_json::to_string(t) {
            out.push_str(&format!("#EXT-ARIA-TRACK:{json_line}\n"));
        }
        if t.source == "local" {
            out.push_str(&format!("{}\n", t.id));
        } else {
            out.push_str(&format!("aria://{}/{}\n", t.source, t.id));
        }
    }
    out
}

fn render_txt(tracks: &[Track]) -> String {
    tracks
        .iter()
        .map(|t| {
            format!(
                "{}:{} | {} - {} [{}]",
                t.source, t.id, t.artist, t.name, t.album
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn parse_imported_playlist(
    content: &str,
    format: PlaylistImportFormat,
) -> Result<(Option<String>, Vec<Track>), String> {
    let trimmed = content.trim();
    if trimmed.is_empty() {
        return Err("Import input is empty".to_string());
    }
    let use_json = match format {
        PlaylistImportFormat::Json => true,
        PlaylistImportFormat::M3u8 => false,
        PlaylistImportFormat::Auto => trimmed.starts_with('{') || trimmed.starts_with('['),
    };

    if use_json {
        let val: Value =
            serde_json::from_str(trimmed).map_err(|e| format!("Invalid playlist JSON: {e}"))?;
        if val.is_array() {
            let tracks: Vec<Track> =
                serde_json::from_value(val).map_err(|e| format!("Invalid Track array: {e}"))?;
            return Ok((None, tracks));
        }
        if let Some(arr) = val.get("tracks") {
            let tracks: Vec<Track> = serde_json::from_value(arr.clone())
                .map_err(|e| format!("Invalid 'tracks' field: {e}"))?;
            let pl_name = val
                .get("name")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            return Ok((pl_name, tracks));
        }
        if let Ok(bundle) = serde_json::from_value::<BackupBundle>(val) {
            if let Some(mut pls) = bundle.playlists {
                if let Some(first) = pls.drain(..).next() {
                    return Ok((Some(first.name), first.tracks));
                }
            }
        }
        return Err("Unsupported playlist JSON shape (expected {name, tracks} or Track[])".to_string());
    }

    let mut pl_name: Option<String> = None;
    let mut tracks = Vec::new();
    let mut pending_extinf: Option<(u64, String, String)> = None;
    let mut pending_aria_track: Option<Track> = None;

    for raw_line in trimmed.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(name_val) = line.strip_prefix("#PLAYLIST:") {
            let n = name_val.trim();
            if !n.is_empty() {
                pl_name = Some(n.to_string());
            }
            continue;
        }
        if let Some(json_str) = line.strip_prefix("#EXT-ARIA-TRACK:") {
            if let Ok(t) = serde_json::from_str::<Track>(json_str.trim()) {
                pending_aria_track = Some(t);
            }
            continue;
        }
        if let Some(info) = line.strip_prefix("#EXTINF:") {
            let (secs_str, title_part) = info.split_once(',').unwrap_or(("0", info));
            let secs = secs_str.trim().parse::<i64>().unwrap_or(0).max(0) as u64;
            let (artist, name) = if let Some((a, t)) = title_part.split_once(" - ") {
                (a.trim().to_string(), t.trim().to_string())
            } else {
                ("Unknown Artist".to_string(), title_part.trim().to_string())
            };
            pending_extinf = Some((secs * 1000, artist, name));
            continue;
        }
        if line.starts_with('#') {
            continue;
        }

        if let Some(t) = pending_aria_track.take() {
            tracks.push(t);
            pending_extinf = None;
            continue;
        }

        if let Some(rest) = line.strip_prefix("aria://") {
            if let Some((src, id)) = rest.split_once('/') {
                let (dur, artist, name) = pending_extinf.take().unwrap_or((
                    0,
                    "Unknown Artist".to_string(),
                    id.to_string(),
                ));
                tracks.push(Track {
                    id: id.trim().to_string(),
                    source: src.trim().to_string(),
                    name,
                    artist,
                    album: String::new(),
                    duration_ms: dur,
                    cover_url: None,
                    qualities: Vec::new(),
                    extra: Value::Null,
                });
                continue;
            }
        }

        let p = Path::new(line);
        if p.exists() {
            tracks.push(local_music::track_from_file(p));
            pending_extinf = None;
        } else {
            let (dur, artist, name) = pending_extinf.take().unwrap_or((
                0,
                "Unknown Artist".to_string(),
                line.to_string(),
            ));
            tracks.push(Track {
                id: line.to_string(),
                source: "local".to_string(),
                name,
                artist,
                album: String::new(),
                duration_ms: dur,
                cover_url: None,
                qualities: Vec::new(),
                extra: Value::Null,
            });
        }
    }

    Ok((pl_name, tracks))
}

fn format_human_readable(val: &Value) -> String {
    if let Some(arr) = val.get("tracks").and_then(|v| v.as_array()) {
        let mut lines = Vec::new();
        if let Some(name) = val.get("name").and_then(|v| v.as_str()) {
            let total = val.get("total").and_then(|v| v.as_u64()).unwrap_or(arr.len() as u64);
            lines.push(format!("Playlist: {name} ({total} tracks)"));
        } else if let Some(total) = val.get("total").and_then(|v| v.as_u64()) {
            lines.push(format!("Tracks ({total}):"));
        }
        for (i, t) in arr.iter().enumerate() {
            let src = t.get("source").and_then(|v| v.as_str()).unwrap_or("");
            let id = t.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let name = t.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let artist = t.get("artist").and_then(|v| v.as_str()).unwrap_or("");
            let album = t.get("album").and_then(|v| v.as_str()).unwrap_or("");
            lines.push(format!(
                "{:>3}. [{}:{}] {} - {}{}",
                i + 1,
                src,
                id,
                artist,
                name,
                if album.is_empty() {
                    String::new()
                } else {
                    format!(" ({album})")
                }
            ));
        }
        return lines.join("\n");
    }
    if let Some(pls) = val.get("playlists").and_then(|v| v.as_array()) {
        let mut lines = vec![format!("Playlists ({}):", pls.len())];
        for pl in pls {
            let id = pl.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let name = pl.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let cnt = pl.get("trackCount").and_then(|v| v.as_u64()).unwrap_or(0);
            lines.push(format!("- {name} ({cnt} tracks) [id: {id}]"));
        }
        return lines.join("\n");
    }
    serde_json::to_string_pretty(val).unwrap_or_else(|_| val.to_string())
}

fn build_schema_json() -> Value {
    json!({
        "name": "aria-cli",
        "version": env!("CARGO_PKG_VERSION"),
        "modes": {
            "online": "Connects automatically via %APPDATA%/Aria/ipc.json when Aria GUI is running; updates UI live.",
            "offline": "Reads/writes %APPDATA%/Aria/library.json atomically when Aria GUI is closed."
        },
        "globalFlags": ["--json", "--compact", "--fields <csv>", "--compact-tracks", "--offline", "--online", "--dry-run"],
        "collections": {
            "favorites": "My Favorites (我喜欢的音乐)",
            "history": "Playback History",
            "playlist": "Any user playlist identified by UUID or name"
        },
        "trackRefFormat": "<source>:<id> (e.g. wy:5257138, tx:0039MnYb0qxYhV, local:C:\\Music\\song.flac)",
        "commands": [
            "status",
            "summary",
            "library search <query> [--scope all|favorites|playlists|history|local]",
            "favorites list [--query ...]",
            "favorites add [--track <json|source:id> | --from-stdin]",
            "favorites remove [--track <source:id> | --from-stdin]",
            "playlist list",
            "playlist show <id|name>",
            "playlist create <name>",
            "playlist rename <id|name> <new_name>",
            "playlist delete <id|name> --yes",
            "playlist add <id|name> [--track <json|source:id> | --from-stdin]",
            "playlist remove <id|name> [--track <source:id> | --from-stdin]",
            "playlist clear <id|name> --yes",
            "playlist dedup <id|name>",
            "playlist sort <id|name> --by name|artist|album|duration|source [--desc]",
            "playlist copy <from> <to> [--track <source:id> | --from-stdin | --all]",
            "playlist move <from> <to> [--track <source:id> | --from-stdin | --all]",
            "playlist export <id|name> [--format json|m3u8|txt] [--out <file>]",
            "playlist import <file|-> [--name <name>] [--format auto|json|m3u8]",
            "history list [--limit N]",
            "history clear --yes",
            "local list [--query ...]",
            "local scan <folder>",
            "music search <keyword> [--source all|wy|tx|kg|kw] [--page N] [--limit N]",
            "music charts [--source wy|tx|kg|kw]",
            "music chart-tracks <source> <chart_id>",
            "music hot-playlists [--source wy|tx|kg|kw]",
            "music playlist-tracks <source> <playlist_id>",
            "track lyric <source:id|json>",
            "track fallback <source:id|json>",
            "track replace <old_source:old_id> [--with-json <json> | --from-stdin]",
            "backup export [--out <file>] [--sources --settings --playlists --favorites --all]",
            "backup import <file|-> [--mode merge|replace] [--sources --settings --playlists --favorites --all]",
            "player status|play|pause|toggle|next|prev|play-playlist <id|name>"
        ],
        "examples": [
            "aria-cli --json --compact-tracks favorites list",
            "aria-cli --json music search \"夜曲\" --source wy --limit 5",
            "aria-cli --json playlist create \"深夜编码\"",
            "aria-cli --json music search \"Lo-fi\" --limit 10 | aria-cli --json playlist add \"深夜编码\" --from-stdin",
            "aria-cli --json playlist move favorites \"华语精选\" --track wy:5257138 --track tx:0039MnYb0qxYhV"
        ]
    })
}
