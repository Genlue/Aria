use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::Duration;

use reqwest::Method;

use crate::models::{
    AppSettings, BackupApplySummary, BackupBundle, BackupImportMode, BackupInspectResult,
    BackupLxSourceItem, BackupScopeSelection, Track, UserPlaylist, WebDavConfig,
    WebDavDownloadResult, WebDavTestResult, WebDavUploadResult,
};
use crate::storage::{atomic_write_bytes, now_epoch_secs, validate_lx_source_id, Storage};

const PROPFIND_BODY: &str = r#"<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:"><d:prop><d:resourcetype/><d:getcontentlength/></d:prop></d:propfind>"#;

pub fn default_backup_file_path(storage: &Storage) -> String {
    let dir = dirs::document_dir()
        .map(|p| p.join("Aria"))
        .unwrap_or_else(|| storage.base_dir().join("backups"));
    dir.join("aria-backup.json").to_string_lossy().to_string()
}

pub fn build_bundle(
    storage: &Storage,
    scopes: &BackupScopeSelection,
    include_credentials: bool,
) -> Result<BackupBundle, String> {
    if !scopes.sources
        && !scopes.settings
        && !scopes.playlists
        && !scopes.quick_playlists
        && !scopes.favorites
    {
        return Err("请至少选择一项需要备份的内容".to_string());
    }

    let library = storage.get_library();
    let active_ids = library.settings.effective_lx_source_ids();
    let mut scope_names = Vec::new();

    let (lx_sources, bundle_active_ids) = if scopes.sources {
        scope_names.push("sources".to_string());
        let metas = storage.list_lx_sources();
        let mut items = Vec::with_capacity(metas.len());
        let mut included_ids = HashSet::new();
        for meta in metas {
            if let Ok(script) = storage.get_lx_source_script(&meta.id) {
                if script.trim().is_empty() {
                    continue;
                }
                let active_order = active_ids.iter().position(|id| id == &meta.id);
                included_ids.insert(meta.id.clone());
                items.push(BackupLxSourceItem {
                    meta,
                    script,
                    is_primary: active_order == Some(0),
                    active_order,
                });
            }
        }
        let filtered_active: Vec<String> = active_ids
            .iter()
            .filter(|id| included_ids.contains(*id))
            .cloned()
            .collect();
        (Some(items), Some(filtered_active))
    } else {
        (None, None)
    };

    let settings = if scopes.settings {
        scope_names.push("settings".to_string());
        let mut s = library.settings.clone();
        if !include_credentials {
            s.webdav_username.clear();
            s.webdav_password.clear();
            s.webdav_last_sync_at = None;
        }
        Some(s)
    } else {
        None
    };

    let playlists = if scopes.playlists {
        scope_names.push("playlists".to_string());
        if scopes.quick_playlists {
            Some(library.playlists.clone())
        } else {
            Some(
                library
                    .playlists
                    .iter()
                    .cloned()
                    .map(|mut p| {
                        p.pinned = false;
                        p
                    })
                    .collect(),
            )
        }
    } else {
        None
    };

    let quick_playlists = if scopes.quick_playlists {
        scope_names.push("quick_playlists".to_string());
        Some(
            library
                .playlists
                .iter()
                .filter(|p| p.pinned)
                .cloned()
                .collect(),
        )
    } else {
        None
    };

    let favorites = if scopes.favorites {
        scope_names.push("favorites".to_string());
        Some(library.favorites.clone())
    } else {
        None
    };

    Ok(BackupBundle {
        format: "aria-backup".to_string(),
        version: 1,
        exported_at: now_epoch_secs(),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        scopes: scope_names,
        lx_sources,
        active_lx_source_ids: bundle_active_ids,
        settings,
        playlists,
        quick_playlists,
        favorites,
    })
}

pub fn parse_bundle(raw_json: &str) -> Result<BackupBundle, String> {
    let clean = raw_json.trim_start_matches('\u{feff}').trim();
    if clean.is_empty() {
        return Err("备份文件内容为空".to_string());
    }
    let bundle: BackupBundle =
        serde_json::from_str(clean).map_err(|e| format!("无法解析备份 JSON：{e}"))?;

    if !bundle.format.is_empty() && bundle.format != "aria-backup" {
        return Err(format!("不支持的备份文件格式：{}", bundle.format));
    }
    if bundle.lx_sources.is_none()
        && bundle.settings.is_none()
        && bundle.playlists.is_none()
        && bundle.quick_playlists.is_none()
        && bundle.favorites.is_none()
    {
        return Err("备份文件中不包含任何可恢复的数据".to_string());
    }
    Ok(bundle)
}

pub fn inspect_bundle(bundle: &BackupBundle) -> BackupInspectResult {
    let sources_count = bundle
        .lx_sources
        .as_ref()
        .map(|list| list.iter().filter(|s| !s.script.trim().is_empty()).count())
        .unwrap_or(0);
    let playlists_count = bundle.playlists.as_ref().map(|v| v.len()).unwrap_or(0);
    let playlist_tracks_count = bundle
        .playlists
        .as_ref()
        .map(|v| v.iter().map(|p| p.tracks.len()).sum())
        .unwrap_or(0);
    let (has_quick_playlists, quick_playlists_count) = match bundle.quick_playlists.as_ref() {
        Some(qp) => (true, qp.len()),
        None => {
            let legacy_pinned = bundle
                .playlists
                .as_ref()
                .map(|v| v.iter().filter(|p| p.pinned).count())
                .unwrap_or(0);
            (legacy_pinned > 0, legacy_pinned)
        }
    };
    let favorites_count = bundle.favorites.as_ref().map(|v| v.len()).unwrap_or(0);
    let has_webdav_credentials = bundle.settings.as_ref().is_some_and(|s| {
        !s.webdav_username.trim().is_empty() || !s.webdav_password.trim().is_empty()
    });

    BackupInspectResult {
        format: bundle.format.clone(),
        version: bundle.version,
        exported_at: bundle.exported_at,
        app_version: bundle.app_version.clone(),
        has_sources: bundle.lx_sources.is_some(),
        sources_count,
        has_settings: bundle.settings.is_some(),
        has_playlists: bundle.playlists.is_some(),
        playlists_count,
        playlist_tracks_count,
        has_quick_playlists,
        quick_playlists_count,
        has_favorites: bundle.favorites.is_some(),
        favorites_count,
        has_webdav_credentials,
    }
}

pub fn export_to_file(
    storage: &Storage,
    path: &str,
    scopes: &BackupScopeSelection,
    include_credentials: bool,
) -> Result<BackupInspectResult, String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("导出路径不能为空".to_string());
    }
    let bundle = build_bundle(storage, scopes, include_credentials)?;
    let inspect = inspect_bundle(&bundle);
    let bytes = serde_json::to_vec_pretty(&bundle).map_err(|e| e.to_string())?;
    atomic_write_bytes(Path::new(trimmed), &bytes)?;
    Ok(inspect)
}

pub fn inspect_file(path: &str) -> Result<BackupInspectResult, String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("备份文件路径不能为空".to_string());
    }
    let content = std::fs::read_to_string(trimmed)
        .map_err(|e| format!("读取备份文件失败 ({trimmed}): {e}"))?;
    let bundle = parse_bundle(&content)?;
    Ok(inspect_bundle(&bundle))
}

pub fn import_from_file(
    storage: &Storage,
    path: &str,
    scopes: &BackupScopeSelection,
    mode: BackupImportMode,
    preserve_credentials: bool,
) -> Result<BackupApplySummary, String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("备份文件路径不能为空".to_string());
    }
    let content = std::fs::read_to_string(trimmed)
        .map_err(|e| format!("读取备份文件失败 ({trimmed}): {e}"))?;
    let bundle = parse_bundle(&content)?;
    apply_bundle(storage, &bundle, scopes, mode, preserve_credentials)
}

pub fn apply_bundle(
    storage: &Storage,
    bundle: &BackupBundle,
    scopes: &BackupScopeSelection,
    mode: BackupImportMode,
    preserve_credentials: bool,
) -> Result<BackupApplySummary, String> {
    let do_sources = scopes.sources && bundle.lx_sources.is_some();
    let do_settings = scopes.settings && bundle.settings.is_some();
    let do_playlists = scopes.playlists && bundle.playlists.is_some();
    let legacy_quick_list: Option<Vec<UserPlaylist>> = if bundle.quick_playlists.is_none() {
        bundle.playlists.as_ref().and_then(|pls| {
            let pinned: Vec<UserPlaylist> = pls.iter().filter(|p| p.pinned).cloned().collect();
            if pinned.is_empty() {
                None
            } else {
                Some(pinned)
            }
        })
    } else {
        None
    };
    let incoming_quick_playlists = bundle
        .quick_playlists
        .as_deref()
        .or(legacy_quick_list.as_deref());
    let do_quick_playlists = scopes.quick_playlists && incoming_quick_playlists.is_some();
    let do_favorites = scopes.favorites && bundle.favorites.is_some();

    if !do_sources && !do_settings && !do_playlists && !do_quick_playlists && !do_favorites {
        return Err("所选恢复范围在备份文件中没有对应数据".to_string());
    }

    let mut imported_sources = 0usize;
    let mut restored_active_ids: Option<Vec<String>> = None;

    if do_sources {
        let items = bundle.lx_sources.as_ref().unwrap();
        let (count, next_active) = apply_lx_sources(storage, items, bundle, mode)?;
        imported_sources = count;
        restored_active_ids = Some(next_active);
    }

    let mut applied_settings = false;
    let mut imported_playlists = 0usize;
    let mut imported_quick_playlists = 0usize;
    let mut imported_favorites = 0usize;

    let library = storage.update_library_with(|lib| {
        if do_settings {
            if let Some(ref incoming_settings) = bundle.settings {
                let prev = lib.settings.clone();
                let mut next = incoming_settings.clone();
                if next.download_dir.trim().is_empty() {
                    next.download_dir = prev.download_dir.clone();
                }
                apply_webdav_credential_policy(&mut next, &prev, preserve_credentials);
                if !do_sources {
                    next.active_lx_source_id = prev.active_lx_source_id.clone();
                    next.active_lx_source_ids = prev.active_lx_source_ids.clone();
                }
                lib.settings = next;
                applied_settings = true;
            }
        }

        if let Some(ref active_ids) = restored_active_ids {
            lib.settings.active_lx_source_ids = Some(active_ids.clone());
            lib.settings.active_lx_source_id = active_ids.first().cloned();
        }

        if do_playlists {
            if let Some(ref incoming_playlists) = bundle.playlists {
                imported_playlists =
                    apply_playlists(&mut lib.playlists, incoming_playlists, mode, do_quick_playlists);
            }
        }

        if do_quick_playlists {
            if let Some(incoming_quick) = incoming_quick_playlists {
                imported_quick_playlists = apply_quick_playlists(
                    &mut lib.playlists,
                    incoming_quick,
                    mode,
                    do_playlists,
                );
            }
        }

        if do_favorites {
            if let Some(ref incoming_favorites) = bundle.favorites {
                imported_favorites =
                    apply_favorites(&mut lib.favorites, incoming_favorites, mode);
            }
        }
    })?;

    let total_quick_playlists = library.playlists.iter().filter(|p| p.pinned).count();
    let lx_sources = storage.list_lx_sources();
    Ok(BackupApplySummary {
        imported_sources,
        total_sources: lx_sources.len(),
        applied_settings,
        imported_playlists,
        total_playlists: library.playlists.len(),
        imported_quick_playlists,
        total_quick_playlists,
        imported_favorites,
        total_favorites: library.favorites.len(),
        library,
        lx_sources,
    })
}

fn apply_webdav_credential_policy(
    next: &mut AppSettings,
    prev: &AppSettings,
    preserve_credentials: bool,
) {
    let incoming_creds_empty =
        next.webdav_username.trim().is_empty() && next.webdav_password.trim().is_empty();
    if preserve_credentials || incoming_creds_empty {
        if !prev.webdav_url.trim().is_empty() {
            next.webdav_url = prev.webdav_url.clone();
        }
        next.webdav_username = prev.webdav_username.clone();
        next.webdav_password = prev.webdav_password.clone();
        if !prev.webdav_remote_path.trim().is_empty() {
            next.webdav_remote_path = prev.webdav_remote_path.clone();
        }
        next.webdav_last_sync_at = prev.webdav_last_sync_at;
    }
}

fn derive_bundle_active_ids(items: &[BackupLxSourceItem], bundle: &BackupBundle) -> Vec<String> {
    if let Some(ref explicit) = bundle.active_lx_source_ids {
        if !explicit.is_empty() {
            return explicit.clone();
        }
        // Explicitly empty active list in bundle (user disabled all)
        if items.iter().all(|i| !i.meta.enabled && i.active_order.is_none() && !i.is_primary) {
            return Vec::new();
        }
    }

    let mut ordered: Vec<(usize, String)> = items
        .iter()
        .filter_map(|item| item.active_order.map(|ord| (ord, item.meta.id.clone())))
        .collect();
    if !ordered.is_empty() {
        ordered.sort_by_key(|(ord, _)| *ord);
        return ordered.into_iter().map(|(_, id)| id).collect();
    }

    let mut out = Vec::new();
    for item in items {
        if item.is_primary && !out.contains(&item.meta.id) {
            out.push(item.meta.id.clone());
        }
    }
    for item in items {
        if item.meta.enabled && !out.contains(&item.meta.id) {
            out.push(item.meta.id.clone());
        }
    }
    out
}

fn apply_lx_sources(
    storage: &Storage,
    items: &[BackupLxSourceItem],
    bundle: &BackupBundle,
    mode: BackupImportMode,
) -> Result<(usize, Vec<String>), String> {
    let valid_items: Vec<&BackupLxSourceItem> = items
        .iter()
        .filter(|i| !i.script.trim().is_empty())
        .collect();
    let incoming_active_raw = derive_bundle_active_ids(items, bundle);

    match mode {
        BackupImportMode::Replace => {
            let old_sources = storage.list_lx_sources();
            for old in &old_sources {
                storage.remove_lx_source_script(&old.id);
            }

            let mut used_ids = HashSet::new();
            let mut id_map = HashMap::new();
            let mut new_metas = Vec::with_capacity(valid_items.len());

            for item in valid_items {
                let candidate_id = if validate_lx_source_id(&item.meta.id).is_ok()
                    && !used_ids.contains(&item.meta.id)
                {
                    item.meta.id.clone()
                } else {
                    uuid::Uuid::new_v4().to_string()
                };
                used_ids.insert(candidate_id.clone());
                id_map.insert(item.meta.id.clone(), candidate_id.clone());

                storage.write_lx_source_script(&candidate_id, &item.script)?;

                let mut meta = item.meta.clone();
                meta.id = candidate_id;
                if meta.name.trim().is_empty() {
                    meta.name = "Custom LX Source".to_string();
                }
                new_metas.push(meta);
            }

            let mut final_active = Vec::new();
            for raw_id in &incoming_active_raw {
                if let Some(mapped) = id_map.get(raw_id) {
                    if !final_active.contains(mapped) {
                        final_active.push(mapped.clone());
                    }
                }
            }
            for meta in &mut new_metas {
                meta.enabled = final_active.contains(&meta.id);
            }

            let count = new_metas.len();
            storage.update_lx_sources_with(|list| {
                *list = new_metas;
            })?;
            Ok((count, final_active))
        }
        BackupImportMode::Merge => {
            let existing = storage.list_lx_sources();
            let mut existing_scripts: HashMap<String, String> = HashMap::new();
            for meta in &existing {
                if let Ok(s) = storage.get_lx_source_script(&meta.id) {
                    existing_scripts.insert(meta.id.clone(), s);
                }
            }

            let mut merged = existing;
            let mut used_ids: HashSet<String> = merged.iter().map(|m| m.id.clone()).collect();
            let mut id_map: HashMap<String, String> = HashMap::new();
            let mut added_count = 0usize;

            for item in valid_items {
                let norm_incoming = item.script.trim();

                // 1. Match by existing ID (refresh script if identical or updated)
                if let Some(pos) = merged.iter().position(|m| m.id == item.meta.id) {
                    let target_id = merged[pos].id.clone();
                    let changed = existing_scripts
                        .get(&target_id)
                        .map(|s| s.trim() != norm_incoming)
                        .unwrap_or(true);
                    if changed {
                        storage.write_lx_source_script(&target_id, &item.script)?;
                        existing_scripts.insert(target_id.clone(), item.script.clone());
                        merged[pos].name = item.meta.name.clone();
                        merged[pos].version = item.meta.version.clone();
                        merged[pos].author = item.meta.author.clone();
                        merged[pos].description = item.meta.description.clone();
                        merged[pos].homepage = item.meta.homepage.clone();
                        merged[pos].origin_url = item.meta.origin_url.clone();
                    }
                    id_map.insert(item.meta.id.clone(), target_id);
                    continue;
                }

                // 2. Match by identical script content (avoid duplicates across devices)
                if let Some((matched_id, _)) = existing_scripts
                    .iter()
                    .find(|(_, script)| script.trim() == norm_incoming)
                {
                    id_map.insert(item.meta.id.clone(), matched_id.clone());
                    continue;
                }

                // 3. New source
                let final_id = if validate_lx_source_id(&item.meta.id).is_ok()
                    && !used_ids.contains(&item.meta.id)
                {
                    item.meta.id.clone()
                } else {
                    uuid::Uuid::new_v4().to_string()
                };
                used_ids.insert(final_id.clone());
                id_map.insert(item.meta.id.clone(), final_id.clone());

                storage.write_lx_source_script(&final_id, &item.script)?;
                existing_scripts.insert(final_id.clone(), item.script.clone());

                let mut meta = item.meta.clone();
                meta.id = final_id;
                if meta.name.trim().is_empty() {
                    meta.name = "Custom LX Source".to_string();
                }
                merged.push(meta);
                added_count += 1;
            }

            let existing_active = storage.get_settings().effective_lx_source_ids();
            let mut final_active: Vec<String> = existing_active
                .into_iter()
                .filter(|id| used_ids.contains(id))
                .collect();
            for raw_id in &incoming_active_raw {
                if let Some(mapped) = id_map.get(raw_id) {
                    if !final_active.contains(mapped) {
                        final_active.push(mapped.clone());
                    }
                }
            }
            for meta in &mut merged {
                meta.enabled = final_active.contains(&meta.id);
            }

            storage.update_lx_sources_with(|list| {
                *list = merged;
            })?;
            Ok((added_count, final_active))
        }
    }
}

fn dedup_tracks(tracks: &[Track]) -> Vec<Track> {
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(tracks.len());
    for t in tracks {
        let key = format!("{}:{}", t.source, t.id);
        if seen.insert(key) {
            out.push(t.clone());
        }
    }
    out
}

fn apply_favorites(
    target: &mut Vec<Track>,
    incoming: &[Track],
    mode: BackupImportMode,
) -> usize {
    match mode {
        BackupImportMode::Replace => {
            let deduped = dedup_tracks(incoming);
            let count = deduped.len();
            *target = deduped;
            count
        }
        BackupImportMode::Merge => {
            let mut seen: HashSet<String> = target
                .iter()
                .map(|t| format!("{}:{}", t.source, t.id))
                .collect();
            let mut added = 0usize;
            for t in incoming {
                let key = format!("{}:{}", t.source, t.id);
                if seen.insert(key) {
                    target.push(t.clone());
                    added += 1;
                }
            }
            added
        }
    }
}

fn apply_playlists(
    target: &mut Vec<UserPlaylist>,
    incoming: &[UserPlaylist],
    mode: BackupImportMode,
    sync_pinned: bool,
) -> usize {
    match mode {
        BackupImportMode::Replace => {
            let local_pinned_ids: HashSet<String> = target
                .iter()
                .filter(|p| p.pinned && !p.id.trim().is_empty())
                .map(|p| p.id.clone())
                .collect();
            let local_pinned_names: HashSet<String> = target
                .iter()
                .filter(|p| p.pinned && !p.name.trim().is_empty())
                .map(|p| p.name.trim().to_string())
                .collect();

            let mut seen_ids = HashSet::new();
            let mut out = Vec::with_capacity(incoming.len());
            for pl in incoming {
                let mut cloned = pl.clone();
                if cloned.id.trim().is_empty() || !seen_ids.insert(cloned.id.clone()) {
                    cloned.id = uuid::Uuid::new_v4().to_string();
                    seen_ids.insert(cloned.id.clone());
                }
                if !sync_pinned {
                    cloned.pinned = local_pinned_ids.contains(&cloned.id)
                        || local_pinned_names.contains(cloned.name.trim());
                }
                cloned.tracks = dedup_tracks(&cloned.tracks);
                out.push(cloned);
            }
            let count = out.len();
            *target = out;
            count
        }
        BackupImportMode::Merge => {
            let mut used_ids: HashSet<String> = target.iter().map(|p| p.id.clone()).collect();
            let mut touched = 0usize;
            for in_pl in incoming {
                let in_name = in_pl.name.trim();
                let match_pos = target
                    .iter()
                    .position(|p| p.id == in_pl.id)
                    .or_else(|| {
                        if in_name.is_empty() {
                            None
                        } else {
                            target.iter().position(|p| p.name.trim() == in_name)
                        }
                    });

                if let Some(pos) = match_pos {
                    let ex = &mut target[pos];
                    let mut seen_tracks: HashSet<String> = ex
                        .tracks
                        .iter()
                        .map(|t| format!("{}:{}", t.source, t.id))
                        .collect();
                    let mut changed = false;
                    for t in &in_pl.tracks {
                        let key = format!("{}:{}", t.source, t.id);
                        if seen_tracks.insert(key) {
                            ex.tracks.push(t.clone());
                            changed = true;
                        }
                    }
                    if sync_pinned && in_pl.pinned && !ex.pinned {
                        ex.pinned = true;
                        changed = true;
                    }
                    if changed {
                        touched += 1;
                    }
                } else {
                    let mut created = in_pl.clone();
                    if created.id.trim().is_empty() || !used_ids.insert(created.id.clone()) {
                        created.id = uuid::Uuid::new_v4().to_string();
                        used_ids.insert(created.id.clone());
                    }
                    if !sync_pinned {
                        created.pinned = false;
                    }
                    created.tracks = dedup_tracks(&created.tracks);
                    target.push(created);
                    touched += 1;
                }
            }
            touched
        }
    }
}

fn apply_quick_playlists(
    target: &mut Vec<UserPlaylist>,
    incoming_quick: &[UserPlaylist],
    mode: BackupImportMode,
    playlists_already_replaced: bool,
) -> usize {
    if mode == BackupImportMode::Replace && !playlists_already_replaced {
        for pl in target.iter_mut() {
            pl.pinned = false;
        }
    }

    let mut used_ids: HashSet<String> = target.iter().map(|p| p.id.clone()).collect();
    let mut touched = 0usize;

    for in_pl in incoming_quick {
        let in_name = in_pl.name.trim();
        let match_pos = target
            .iter()
            .position(|p| !p.id.trim().is_empty() && p.id == in_pl.id)
            .or_else(|| {
                if in_name.is_empty() {
                    None
                } else {
                    target.iter().position(|p| p.name.trim() == in_name)
                }
            });

        if let Some(pos) = match_pos {
            let ex = &mut target[pos];
            let mut changed = false;
            if !ex.pinned {
                ex.pinned = true;
                changed = true;
            }
            let mut seen_tracks: HashSet<String> = ex
                .tracks
                .iter()
                .map(|t| format!("{}:{}", t.source, t.id))
                .collect();
            for t in &in_pl.tracks {
                let key = format!("{}:{}", t.source, t.id);
                if seen_tracks.insert(key) {
                    ex.tracks.push(t.clone());
                    changed = true;
                }
            }
            if changed || mode == BackupImportMode::Replace {
                touched += 1;
            }
        } else {
            let mut created = in_pl.clone();
            if created.id.trim().is_empty() || !used_ids.insert(created.id.clone()) {
                created.id = uuid::Uuid::new_v4().to_string();
                used_ids.insert(created.id.clone());
            }
            created.pinned = true;
            created.tracks = dedup_tracks(&created.tracks);
            target.push(created);
            touched += 1;
        }
    }

    touched
}

/* ---- WebDAV Client (Jianguoyun / 坚果云 & Standard WebDAV) ---- */

pub fn normalize_webdav_urls(
    base_url: &str,
    remote_path: &str,
) -> Result<(String, Vec<String>, String), String> {
    let base_raw = base_url.trim();
    if base_raw.is_empty() {
        return Err("请填写 WebDAV 服务器地址".to_string());
    }
    if !base_raw.starts_with("http://") && !base_raw.starts_with("https://") {
        return Err("WebDAV 服务器地址必须以 http:// 或 https:// 开头".to_string());
    }
    let base_clean = base_raw.trim_end_matches('/').to_string();

    let path_clean = remote_path.trim().replace('\\', "/");
    let raw_segments: Vec<&str> = path_clean
        .split('/')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();

    let segments: Vec<&str> = if raw_segments.is_empty() {
        vec!["Aria", "aria-backup.json"]
    } else {
        raw_segments
    };

    for seg in &segments {
        if *seg == "." || *seg == ".." {
            return Err("远程文件路径不能包含 . 或 ..".to_string());
        }
    }

    let encoded: Vec<String> = segments
        .iter()
        .map(|s| urlencoding::encode(s).into_owned())
        .collect();

    let mut parent_urls = Vec::new();
    if encoded.len() > 1 {
        let mut acc = base_clean.clone();
        for seg in &encoded[..encoded.len() - 1] {
            acc = format!("{acc}/{seg}");
            parent_urls.push(format!("{acc}/"));
        }
    }
    let file_url = format!("{base_clean}/{}", encoded.join("/"));
    Ok((base_clean, parent_urls, file_url))
}

fn validate_webdav_credentials(config: &WebDavConfig) -> Result<(&str, &str), String> {
    let user = config.username.trim();
    let pass = config.password.trim();
    if user.is_empty() {
        return Err("请填写 WebDAV 用户名（坚果云为注册邮箱）".to_string());
    }
    if pass.is_empty() {
        return Err("请填写 WebDAV 密码（坚果云需使用应用专用密码）".to_string());
    }
    Ok((user, pass))
}

pub fn map_webdav_status(status: reqwest::StatusCode, action: &str) -> String {
    let code = status.as_u16();
    match code {
        401 => "WebDAV 认证失败 (401)：请检查用户名与密码（坚果云需在「安全选项 → 第三方应用管理」生成应用专用密码，勿使用登录密码）".to_string(),
        403 => "WebDAV 访问被拒绝 (403)：账号无权限访问该目录，或坚果云应用专用密码权限不足".to_string(),
        404 => "WebDAV 地址或文件不存在 (404)：请检查服务器地址与远程文件路径".to_string(),
        409 => "WebDAV 目录冲突 (409)：远程父目录不存在或路径与现有资源冲突".to_string(),
        423 => "WebDAV 文件被锁定 (423)：请稍后重试".to_string(),
        507 => "WebDAV 云端剩余空间不足 (507)".to_string(),
        _ => format!("{action}失败：服务器返回 HTTP {code}"),
    }
}

pub async fn webdav_test(
    client: &reqwest::Client,
    config: &WebDavConfig,
) -> Result<WebDavTestResult, String> {
    let (user, pass) = validate_webdav_credentials(config)?;
    let (base_clean, _, file_url) = normalize_webdav_urls(&config.url, &config.remote_path)?;
    let propfind = Method::from_bytes(b"PROPFIND").map_err(|e| e.to_string())?;

    let root_url = format!("{base_clean}/");
    let resp = client
        .request(propfind.clone(), &root_url)
        .basic_auth(user, Some(pass))
        .header("Depth", "0")
        .header("Content-Type", "application/xml; charset=utf-8")
        .body(PROPFIND_BODY)
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .map_err(|e| format!("连接 WebDAV 服务器失败：{e}"))?;

    if !resp.status().is_success() {
        return Err(map_webdav_status(resp.status(), "连接测试"));
    }

    // Best-effort check whether remote backup file already exists
    let mut remote_exists = false;
    let mut remote_bytes = None;
    if let Ok(file_resp) = client
        .request(propfind, &file_url)
        .basic_auth(user, Some(pass))
        .header("Depth", "0")
        .header("Content-Type", "application/xml; charset=utf-8")
        .body(PROPFIND_BODY)
        .timeout(Duration::from_secs(12))
        .send()
        .await
    {
        if file_resp.status().is_success() {
            remote_exists = true;
            if let Some(len) = file_resp
                .headers()
                .get(reqwest::header::CONTENT_LENGTH)
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.trim().parse::<u64>().ok())
            {
                if len > 0 {
                    remote_bytes = Some(len);
                }
            }
            if let Ok(xml) = file_resp.text().await {
                if remote_bytes.is_none() {
                    remote_bytes = extract_xml_content_length(&xml);
                }
            }
        }
    }

    let message = if remote_exists {
        "连接成功，且云端已存在备份文件".to_string()
    } else {
        "连接成功，云端尚未创建备份文件（上传时将自动创建目录与文件）".to_string()
    };

    Ok(WebDavTestResult {
        ok: true,
        message,
        remote_exists,
        remote_bytes,
    })
}

fn extract_xml_content_length(xml: &str) -> Option<u64> {
    let lower = xml.to_ascii_lowercase();
    let start_tag_pos = lower.find("getcontentlength")?;
    let after_open = &xml[start_tag_pos..];
    let gt = after_open.find('>')?;
    let rest = &after_open[gt + 1..];
    let lt = rest.find('<')?;
    rest[..lt].trim().parse::<u64>().ok()
}

async fn ensure_webdav_parents(
    client: &reqwest::Client,
    parent_urls: &[String],
    user: &str,
    pass: &str,
) -> Result<(), String> {
    let mkcol = Method::from_bytes(b"MKCOL").map_err(|e| e.to_string())?;
    for dir_url in parent_urls {
        let resp = client
            .request(mkcol.clone(), dir_url)
            .basic_auth(user, Some(pass))
            .timeout(Duration::from_secs(15))
            .send()
            .await
            .map_err(|e| format!("创建云端目录失败：{e}"))?;

        let code = resp.status().as_u16();
        // RFC 4918: 201 Created, 405 Method Not Allowed (already exists)
        if resp.status().is_success() || code == 405 || code == 301 || code == 302 {
            continue;
        }
        return Err(map_webdav_status(resp.status(), "创建云端目录"));
    }
    Ok(())
}

fn persist_webdav_settings(
    storage: &Storage,
    config: &WebDavConfig,
    synced_at: Option<u64>,
) -> Result<AppSettings, String> {
    let lib = storage.update_library_with(|lib| {
        lib.settings.webdav_url = config.url.trim().to_string();
        lib.settings.webdav_username = config.username.trim().to_string();
        lib.settings.webdav_password = config.password.clone();
        lib.settings.webdav_remote_path = if config.remote_path.trim().is_empty() {
            "Aria/aria-backup.json".to_string()
        } else {
            config.remote_path.trim().to_string()
        };
        if let Some(ts) = synced_at {
            lib.settings.webdav_last_sync_at = Some(ts);
        }
    })?;
    Ok(lib.settings)
}

pub async fn webdav_upload(
    storage: &Storage,
    client: &reqwest::Client,
    config: &WebDavConfig,
    scopes: &BackupScopeSelection,
    include_credentials: bool,
) -> Result<WebDavUploadResult, String> {
    let (user, pass) = validate_webdav_credentials(config)?;
    let (_, parent_urls, file_url) = normalize_webdav_urls(&config.url, &config.remote_path)?;

    let bundle = build_bundle(storage, scopes, include_credentials)?;
    let inspect = inspect_bundle(&bundle);
    let payload = serde_json::to_vec_pretty(&bundle).map_err(|e| e.to_string())?;
    let bytes_uploaded = payload.len();

    ensure_webdav_parents(client, &parent_urls, user, pass).await?;

    let resp = client
        .put(&file_url)
        .basic_auth(user, Some(pass))
        .header("Content-Type", "application/json; charset=utf-8")
        .body(payload)
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| format!("上传备份到云端失败：{e}"))?;

    if !resp.status().is_success() {
        return Err(map_webdav_status(resp.status(), "上传云端备份"));
    }

    let synced_at = now_epoch_secs();
    let settings = persist_webdav_settings(storage, config, Some(synced_at))?;

    Ok(WebDavUploadResult {
        synced_at,
        bytes_uploaded,
        inspect,
        settings,
    })
}

pub async fn webdav_inspect(
    client: &reqwest::Client,
    config: &WebDavConfig,
) -> Result<BackupInspectResult, String> {
    let (user, pass) = validate_webdav_credentials(config)?;
    let (_, _, file_url) = normalize_webdav_urls(&config.url, &config.remote_path)?;

    let resp = client
        .get(&file_url)
        .basic_auth(user, Some(pass))
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| format!("拉取云端备份信息失败：{e}"))?;

    if resp.status().as_u16() == 404 {
        return Err("云端尚未找到备份文件 (404)：请确认远程路径是否正确，或先上传一次备份".to_string());
    }
    if !resp.status().is_success() {
        return Err(map_webdav_status(resp.status(), "读取云端备份"));
    }

    let text = resp
        .text()
        .await
        .map_err(|e| format!("读取云端响应内容失败：{e}"))?;
    let bundle = parse_bundle(&text)?;
    Ok(inspect_bundle(&bundle))
}

pub async fn webdav_download(
    storage: &Storage,
    client: &reqwest::Client,
    config: &WebDavConfig,
    scopes: &BackupScopeSelection,
    mode: BackupImportMode,
    preserve_credentials: bool,
) -> Result<WebDavDownloadResult, String> {
    let (user, pass) = validate_webdav_credentials(config)?;
    let (_, _, file_url) = normalize_webdav_urls(&config.url, &config.remote_path)?;

    let resp = client
        .get(&file_url)
        .basic_auth(user, Some(pass))
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| format!("从云端拉取备份失败：{e}"))?;

    if resp.status().as_u16() == 404 {
        return Err("云端尚未找到备份文件 (404)：请确认远程路径是否正确，或先上传一次备份".to_string());
    }
    if !resp.status().is_success() {
        return Err(map_webdav_status(resp.status(), "拉取云端备份"));
    }

    let text = resp
        .text()
        .await
        .map_err(|e| format!("读取云端备份内容失败：{e}"))?;
    let bundle = parse_bundle(&text)?;

    // Ensure current WebDAV config is saved before applying so preserve_credentials keeps active config
    let _ = persist_webdav_settings(storage, config, None);
    let mut summary = apply_bundle(storage, &bundle, scopes, mode, preserve_credentials)?;

    let synced_at = now_epoch_secs();
    let updated_settings = persist_webdav_settings(storage, config, Some(synced_at))?;
    summary.library.settings = updated_settings;

    Ok(WebDavDownloadResult { synced_at, summary })
}
