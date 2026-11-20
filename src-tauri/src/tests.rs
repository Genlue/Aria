use std::collections::HashMap;
use std::path::PathBuf;

use crate::audio_proxy::AudioProxy;
use crate::cache::{make_track_key, CacheManager};
use crate::local_music::{copy_cached_to_download, parse_filename_artist_title};
use crate::models::{
    AppSettings, CacheStats, CachedAudioEntry, ChartInfo, DownloadRecord, LibraryState,
    LxSourceMeta, LyricData, PlaylistDetail, PlaylistSummary, ProxyHttpRequest, ProxyHttpResponse,
    SearchResult, StreamInfo, Track, UpdateInfo, UserPlaylist,
};
use crate::sources::{clean_music_text, match_track_score, pick_best_match, MusicEngine};
use crate::storage::{parse_lx_header, Storage};
use crate::updater::{is_newer_version, parse_semver_tuple, pick_best_installer_asset};

fn sample_track() -> Track {
    Track {
        id: "5257138".to_string(),
        source: "wy".to_string(),
        name: "屋顶".to_string(),
        artist: "周杰伦 / 温岚".to_string(),
        album: "Fantasy".to_string(),
        duration_ms: 319000,
        cover_url: Some("https://example.com/cover.jpg".to_string()),
        qualities: vec!["128k".to_string(), "320k".to_string()],
        extra: serde_json::json!({ "fee": 0 }),
    }
}

fn temp_test_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aria_test_{name}_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn dto_camel_case_serialization_roundtrip() {
    let track = sample_track();
    let json = serde_json::to_value(&track).expect("serialize track");
    assert_eq!(json["durationMs"], 319000);
    assert_eq!(json["coverUrl"], "https://example.com/cover.jpg");
    let decoded: Track = serde_json::from_value(json).expect("deserialize track");
    assert_eq!(decoded, track);

    let sr = SearchResult {
        tracks: vec![track.clone()],
        total: 1,
        page: 1,
        limit: 30,
        source: "wy".to_string(),
    };
    let sr_val = serde_json::to_value(&sr).unwrap();
    assert_eq!(sr_val["tracks"][0]["name"], "屋顶");

    let chart = ChartInfo {
        id: "19723756".to_string(),
        source: "wy".to_string(),
        name: "飙升榜".to_string(),
        description: "desc".to_string(),
        cover_url: None,
        update_freq: "每天更新".to_string(),
    };
    let chart_val = serde_json::to_value(&chart).unwrap();
    assert_eq!(chart_val["updateFreq"], "每天更新");

    let pd = PlaylistDetail {
        summary: PlaylistSummary {
            id: "1".to_string(),
            source: "wy".to_string(),
            name: "Hot".to_string(),
            creator: "Aria".to_string(),
            cover_url: None,
            play_count: 1000,
            track_count: 1,
        },
        tracks: vec![track.clone()],
    };
    let pd_val = serde_json::to_value(&pd).unwrap();
    assert_eq!(pd_val["summary"]["playCount"], 1000);
    assert_eq!(pd_val["summary"]["trackCount"], 1);

    let stream = StreamInfo {
        url: "https://cdn.example.com/a.mp3".to_string(),
        proxy_url: "http://127.0.0.1:9999/stream/abc".to_string(),
        quality: "320k".to_string(),
        source: "wy".to_string(),
        headers: HashMap::new(),
        cached: true,
    };
    let stream_val = serde_json::to_value(&stream).unwrap();
    assert_eq!(stream_val["proxyUrl"], "http://127.0.0.1:9999/stream/abc");
    assert_eq!(stream_val["cached"], true);

    let lyric = LyricData {
        lyric: "[00:00.00]Test".to_string(),
        tlyric: Some("[00:00.00]测试".to_string()),
        rlyric: None,
    };
    let lyric_dec: LyricData =
        serde_json::from_value(serde_json::to_value(&lyric).unwrap()).unwrap();
    assert_eq!(lyric_dec, lyric);

    let lib = LibraryState {
        favorites: vec![track.clone()],
        playlists: vec![UserPlaylist {
            id: "pl-1".to_string(),
            name: "Favs".to_string(),
            created_at: 123,
            tracks: vec![track.clone()],
        }],
        history: vec![track.clone()],
        settings: AppSettings::default(),
    };
    let lib_val = serde_json::to_value(&lib).unwrap();
    assert_eq!(lib_val["settings"]["showTranslation"], true);
    assert_eq!(lib_val["settings"]["defaultSource"], "all");

    let lx = LxSourceMeta {
        id: "lx-1".to_string(),
        name: "Test LX".to_string(),
        version: "1.0.0".to_string(),
        author: "Tester".to_string(),
        description: "Desc".to_string(),
        homepage: "https://example.com".to_string(),
        origin_url: Some("https://example.com/s.js".to_string()),
        enabled: true,
        created_at: 100,
    };
    let lx_val = serde_json::to_value(&lx).unwrap();
    assert_eq!(lx_val["originUrl"], "https://example.com/s.js");

    let preq = ProxyHttpRequest {
        url: "https://example.com".to_string(),
        method: Some("GET".to_string()),
        headers: None,
        body: None,
        timeout_ms: Some(5000),
    };
    let preq_val = serde_json::to_value(&preq).unwrap();
    assert_eq!(preq_val["timeoutMs"], 5000);

    let presp = ProxyHttpResponse {
        status_code: 200,
        headers: HashMap::new(),
        set_cookies: vec!["a=1; Path=/".to_string(), "b=2; Path=/".to_string()],
        body: "ok".to_string(),
        is_base64: false,
    };
    let presp_val = serde_json::to_value(&presp).unwrap();
    assert_eq!(presp_val["statusCode"], 200);
    assert_eq!(presp_val["isBase64"], false);
    assert_eq!(presp_val["setCookies"].as_array().unwrap().len(), 2);

    let dl = DownloadRecord {
        id: "dl-1".to_string(),
        track,
        file_path: "C:\\Music\\a.mp3".to_string(),
        size_bytes: 1024,
        quality: "320k".to_string(),
        downloaded_at: 999,
    };
    let dl_val = serde_json::to_value(&dl).unwrap();
    assert_eq!(dl_val["filePath"], "C:\\Music\\a.mp3");
    assert_eq!(dl_val["sizeBytes"], 1024);
}

#[test]
fn lx_header_parser_extracts_metadata() {
    let script = r#"
/**
 * @name 六音音源
 * @description 支持多平台无损音乐解析
 * @version 1.2.3
 * @author SixYin
 * @homepage https://github.com/example/lx-source
 */
const { EVENT_NAMES, on, send } = window.lx;
"#;
    let parsed = parse_lx_header(script);
    assert_eq!(parsed.name, "六音音源");
    assert_eq!(parsed.description, "支持多平台无损音乐解析");
    assert_eq!(parsed.version, "1.2.3");
    assert_eq!(parsed.author, "SixYin");
    assert_eq!(parsed.homepage, "https://github.com/example/lx-source");
}

#[test]
fn storage_persists_library_playlists_and_lx_sources() {
    let dir = temp_test_dir("storage");
    let track = sample_track();

    {
        let storage = Storage::new_in_dir(dir.clone()).expect("init storage");
        assert!(storage.toggle_favorite(track.clone()).unwrap());
        let pl = storage.create_playlist("Night Chill".to_string()).unwrap();
        storage.add_to_playlist(&pl.id, track.clone()).unwrap();
        storage.record_history(track.clone()).unwrap();

        let mut settings = storage.get_settings();
        settings.quality = "flac".to_string();
        storage.save_settings(settings).unwrap();

        let script = "/**\n * @name DemoSource\n * @version 2.0\n * @author Dev\n */\nconsole.log('hi');";
        let meta = storage
            .import_lx_source(script, Some("https://example.com/demo.js".to_string()))
            .unwrap();
        storage.set_active_lx_source(Some(meta.id.clone())).unwrap();
        assert_eq!(storage.get_lx_source_script(&meta.id).unwrap(), script);
    }

    // Reload from disk to verify atomic persistence
    let reloaded = Storage::new_in_dir(dir.clone()).expect("reload storage");
    let lib = reloaded.get_library();
    assert_eq!(lib.favorites.len(), 1);
    assert_eq!(lib.favorites[0].name, "屋顶");
    assert_eq!(lib.playlists.len(), 1);
    assert_eq!(lib.playlists[0].tracks.len(), 1);
    assert_eq!(lib.history.len(), 1);
    assert_eq!(lib.settings.quality, "flac");
    assert!(lib.settings.active_lx_source_id.is_some());

    let lx_list = reloaded.list_lx_sources();
    assert_eq!(lx_list.len(), 1);
    assert_eq!(lx_list[0].name, "DemoSource");

    let pl_id = lib.playlists[0].id.clone();
    reloaded
        .remove_from_playlist(&pl_id, &track.id, &track.source)
        .unwrap();
    assert!(reloaded.get_library().playlists[0].tracks.is_empty());
    assert!(reloaded.delete_playlist(&pl_id).unwrap());

    let lx_id = lx_list[0].id.clone();
    assert!(reloaded.remove_lx_source(&lx_id).unwrap());
    assert!(reloaded.get_library().settings.active_lx_source_id.is_none());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn local_filename_fallback_parses_artist_and_title() {
    let (artist, title) =
        parse_filename_artist_title(std::path::Path::new("C:\\Music\\周杰伦 - 晴天.mp3"));
    assert_eq!(artist, "周杰伦");
    assert_eq!(title, "晴天");

    let (artist2, title2) = parse_filename_artist_title(std::path::Path::new("instrumental.flac"));
    assert_eq!(artist2, "Unknown Artist");
    assert_eq!(title2, "instrumental");
}

#[tokio::test]
async fn audio_proxy_serves_local_file_with_range_and_cors() {
    let dir = temp_test_dir("proxy");
    let file_path = dir.join("sample.mp3");
    let payload = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    std::fs::write(&file_path, payload).unwrap();

    let proxy = AudioProxy::start().await.expect("start audio proxy");
    let proxy_url = proxy
        .register(file_path.to_string_lossy().to_string(), HashMap::new())
        .await;

    let client = reqwest::Client::new();

    // Full GET + CORS check
    let full_resp = client.get(&proxy_url).send().await.expect("GET full");
    assert_eq!(full_resp.status(), 200);
    assert_eq!(
        full_resp
            .headers()
            .get("access-control-allow-origin")
            .and_then(|v| v.to_str().ok()),
        Some("*")
    );
    assert_eq!(
        full_resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok()),
        Some("audio/mpeg")
    );
    assert_eq!(full_resp.bytes().await.unwrap().as_ref(), payload);

    // Range GET check
    let range_resp = client
        .get(&proxy_url)
        .header("Range", "bytes=10-15")
        .send()
        .await
        .expect("GET range");
    assert_eq!(range_resp.status(), 206);
    assert_eq!(
        range_resp
            .headers()
            .get("content-range")
            .and_then(|v| v.to_str().ok()),
        Some("bytes 10-15/36")
    );
    assert_eq!(range_resp.bytes().await.unwrap().as_ref(), b"ABCDEF");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn strict_track_matcher_prevents_cover_instrumental_and_remix_mismatch() {
    assert_eq!(
        clean_music_text("Don&apos;t&nbsp;Cry &amp; <em>晴天</em>"),
        "Don't Cry & 晴天"
    );

    let target = Track {
        id: "0039MnYb0qxYhV".to_string(),
        source: "tx".to_string(),
        name: "晴天".to_string(),
        artist: "周杰伦".to_string(),
        album: "叶惠美".to_string(),
        duration_ms: 269_000,
        cover_url: None,
        qualities: vec!["128k".to_string(), "320k".to_string()],
        extra: serde_json::Value::Null,
    };

    // 1. Cover songs on NetEase must be strictly rejected
    let wy_cover_1 = Track {
        id: "2668397359".to_string(),
        source: "wy".to_string(),
        name: "晴天 (原唱 周杰伦)".to_string(),
        artist: "RyaVocal".to_string(),
        album: "晴天".to_string(),
        duration_ms: 270_738,
        cover_url: None,
        qualities: vec!["320k".to_string()],
        extra: serde_json::Value::Null,
    };
    let wy_cover_2 = Track {
        id: "3443412579".to_string(),
        source: "wy".to_string(),
        name: "晴天".to_string(),
        artist: "舟子".to_string(),
        album: "晴天".to_string(),
        duration_ms: 252_760,
        cover_url: None,
        qualities: vec!["320k".to_string()],
        extra: serde_json::Value::Null,
    };
    // 2. Instrumental (伴奏) and DJ/Remix versions by the original artist must also be rejected
    let kw_inst = Track {
        id: "51685512".to_string(),
        source: "kw".to_string(),
        name: "晴天 (KTV版伴奏)".to_string(),
        artist: "周杰伦".to_string(),
        album: "".to_string(),
        duration_ms: 269_000,
        cover_url: None,
        qualities: vec!["320k".to_string()],
        extra: serde_json::Value::Null,
    };
    let kw_dj = Track {
        id: "343481109".to_string(),
        source: "kw".to_string(),
        name: "晴天 (DJ版)".to_string(),
        artist: "周杰伦".to_string(),
        album: "".to_string(),
        duration_ms: 284_000,
        cover_url: None,
        qualities: vec!["128k".to_string()],
        extra: serde_json::Value::Null,
    };
    // 3. Genuine original track on another platform must match with a high score
    let kw_original = Track {
        id: "228908".to_string(),
        source: "kw".to_string(),
        name: "晴天".to_string(),
        artist: "周杰伦".to_string(),
        album: "叶惠美".to_string(),
        duration_ms: 269_000,
        cover_url: None,
        qualities: vec!["320k".to_string()],
        extra: serde_json::Value::Null,
    };

    assert!(match_track_score(&target, &wy_cover_1).is_none());
    assert!(match_track_score(&target, &wy_cover_2).is_none());
    assert!(match_track_score(&target, &kw_inst).is_none());
    assert!(match_track_score(&target, &kw_dj).is_none());
    assert!(match_track_score(&target, &kw_original).unwrap_or(0) >= 60);

    // When only covers/instrumentals are present, pick_best_match must return None
    let bad_pool = vec![wy_cover_1, wy_cover_2, kw_inst, kw_dj];
    assert!(pick_best_match(&target, &bad_pool).is_none());

    // Multi-artist & alias matching (e.g. "G.E.M.邓紫棋" vs "邓紫棋", "周杰伦 / 温岚" vs "周杰伦&温岚")
    let gem_target = Track {
        id: "1".to_string(),
        source: "wy".to_string(),
        name: "光年之外".to_string(),
        artist: "G.E.M.邓紫棋".to_string(),
        album: "光年之外".to_string(),
        duration_ms: 235_000,
        cover_url: None,
        qualities: vec![],
        extra: serde_json::Value::Null,
    };
    let gem_cand = Track {
        id: "2".to_string(),
        source: "tx".to_string(),
        name: "光年之外".to_string(),
        artist: "邓紫棋".to_string(),
        album: "光年之外".to_string(),
        duration_ms: 235_000,
        cover_url: None,
        qualities: vec![],
        extra: serde_json::Value::Null,
    };
    assert!(match_track_score(&gem_target, &gem_cand).unwrap_or(0) >= 55);
}

#[tokio::test]
async fn live_music_engine_search_charts_lyric_and_url() {
    let engine = MusicEngine::new().expect("create music engine");
    let proxy = AudioProxy::start().await.expect("start proxy");

    // 1. Live NetEase & Kuwo search
    let sr = engine
        .search("wy", "林俊杰 江南", 1, 5)
        .await
        .expect("live NetEase search");
    assert!(!sr.tracks.is_empty(), "expected non-empty NetEase search results");
    assert_eq!(sr.tracks[0].name, "江南");

    let kw_sr = engine
        .search("kw", "周杰伦 晴天", 1, 5)
        .await
        .expect("live Kuwo search");
    assert!(!kw_sr.tracks.is_empty(), "expected non-empty Kuwo search results");

    let kg_sr = engine
        .search("kg", "周杰伦 晴天", 1, 5)
        .await
        .expect("live Kugou search");
    assert!(!kg_sr.tracks.is_empty(), "expected non-empty Kugou search results");
    assert!(
        kg_sr.tracks[0].cover_url.is_some(),
        "expected Kugou union_cover to be extracted"
    );

    // 2. Live NetEase charts
    let charts = engine.get_charts("wy").await.expect("live NetEase charts");
    assert!(!charts.is_empty(), "expected non-empty NetEase charts");

    // 3. Live lyric fetch
    let track = &sr.tracks[0];
    let lyric = engine.get_lyric(track).await.expect("live lyric fetch");
    assert!(!lyric.lyric.trim().is_empty(), "expected non-empty lyric");

    // 4. Live playable URL resolution + proxy verification
    let stream = engine
        .get_url(track, "320k", &proxy)
        .await
        .expect("live playable URL resolution");
    assert!(
        stream.url.starts_with("http://") || stream.url.starts_with("https://"),
        "expected HTTP(S) stream url, got {}",
        stream.url
    );
    assert!(stream.proxy_url.starts_with("http://127.0.0.1:"));

    // 5. Verify cross-source fallback: a Kugou VIP track ("江南 - 林俊杰") falls back to NetEase's genuine original
    let vip_kg = Track {
        id: "b83dbb8e3dd3fcf86bf32690b91547f5".to_string(),
        source: "kg".to_string(),
        name: "江南".to_string(),
        artist: "林俊杰".to_string(),
        album: "第二天堂".to_string(),
        duration_ms: 267_946,
        cover_url: None,
        qualities: vec!["128k".to_string()],
        extra: serde_json::json!({ "hash": "b83dbb8e3dd3fcf86bf32690b91547f5" }),
    };
    let fallback_stream = engine
        .get_url(&vip_kg, "320k", &proxy)
        .await
        .expect("cross-source fallback stream for 江南 - 林俊杰");
    assert!(
        !fallback_stream.url.is_empty(),
        "expected fallback playable URL"
    );
    assert_eq!(fallback_stream.source, "wy");

    // 6. Verify strict anti-mismatch: searching fallback candidates for "晴天 - 周杰伦" (tx)
    //    must NEVER return any NetEase cover singer (RyaVocal / 舟子 / GYBeat)!
    let jay_tx = Track {
        id: "0039MnYb0qxYhV".to_string(),
        source: "tx".to_string(),
        name: "晴天".to_string(),
        artist: "周杰伦".to_string(),
        album: "叶惠美".to_string(),
        duration_ms: 269_000,
        cover_url: None,
        qualities: vec!["320k".to_string()],
        extra: serde_json::Value::Null,
    };
    let jay_candidates = engine.find_fallback_candidates(&jay_tx).await;
    assert!(!jay_candidates.is_empty(), "expected genuine fallback candidates on kw/kg");
    for cand in &jay_candidates {
        assert!(
            cand.artist.contains("周杰伦"),
            "candidate artist must be 周杰伦, got {} ({})",
            cand.artist,
            cand.source
        );
    }
}

#[tokio::test]
async fn cache_manager_persists_audio_lyrics_lru_and_cleanup() {
    let dir = temp_test_dir("cache");
    let track1 = sample_track();
    let mut track2 = sample_track();
    track2.id = "9990002".to_string();
    track2.name = "晴天".to_string();

    let cache = CacheManager::new(&dir).expect("init cache manager");

    // 1. Store audio at FLAC and verify both exact (flac) and lower-quality (320k) lookup hit
    let audio_bytes = vec![0xABu8; 64 * 1024];
    let entry1 = cache
        .store_audio_bytes_sync(track1.clone(), "flac", "flac", "wy", "flac", &audio_bytes, 0)
        .expect("store track1");
    assert_eq!(entry1.size_bytes, 64 * 1024);

    let (hit_path, hit_entry) = cache
        .lookup_audio(&track1, "320k")
        .expect("higher quality cached flac should satisfy 320k lookup");
    assert!(hit_path.exists());
    assert_eq!(hit_entry.actual_quality, "flac");
    assert!(hit_entry.play_count >= 2);

    // 2. Store lyric and verify reload persistence
    let lyric = LyricData {
        lyric: "[00:00.00]半夜睡不着觉".to_string(),
        tlyric: Some("[00:00.00]Can't sleep at midnight".to_string()),
        rlyric: None,
    };
    cache.save_lyric(&track1, &lyric).expect("save lyric");
    let hit_lyric = cache.lookup_lyric(&track1).expect("lyric hit");
    assert_eq!(hit_lyric, lyric);

    // 3. Copy cached audio straight to downloads folder
    let storage = Storage::new_in_dir(dir.clone()).expect("init storage");
    let dl = copy_cached_to_download(&storage, &track1, &hit_path, &hit_entry.actual_quality)
        .await
        .expect("copy cached to download");
    assert_eq!(dl.size_bytes, 64 * 1024);
    assert!(std::path::Path::new(&dl.file_path).exists());

    // 4. Test LRU eviction respecting protected active track
    cache.set_protected_track(Some(make_track_key(&track1)));
    let audio_bytes2 = vec![0xCDu8; 80 * 1024];
    let entry2 = cache
        .store_audio_bytes_sync(track2.clone(), "320k", "320k", "wy", "mp3", &audio_bytes2, 0)
        .expect("store track2");
    assert_eq!(cache.list_audio_entries().len(), 2);

    // Limit to 70 KB: track1 (64 KB) is protected, so track2 (80 KB) must be evicted!
    cache.evict_to_limit(70 * 1024);
    assert!(cache.has_audio_cached(&track1, "flac"));
    assert!(!cache.has_audio_cached(&track2, "320k"));
    let _ = entry2;

    // 5. Reload from disk and verify stats & API cache cleanup
    let reloaded = CacheManager::new(&dir).expect("reload cache manager");
    reloaded.put_cached_charts("wy", vec![]);
    let stats: CacheStats = reloaded.get_stats(true, 1024);
    assert_eq!(stats.audio_count, 1);
    assert_eq!(stats.audio_bytes, 64 * 1024);
    assert_eq!(stats.lyric_count, 1);
    assert_eq!(stats.api_entry_count, 1);

    // Scoped cleanup
    reloaded.clear("api").expect("clear api");
    assert_eq!(reloaded.get_stats(true, 1024).api_entry_count, 0);
    assert_eq!(reloaded.get_stats(true, 1024).audio_count, 1);

    reloaded.clear("lyrics").expect("clear lyrics");
    assert_eq!(reloaded.get_stats(true, 1024).lyric_count, 0);
    assert_eq!(reloaded.get_stats(true, 1024).audio_count, 1);

    reloaded.clear("all").expect("clear all");
    let final_stats = reloaded.get_stats(true, 1024);
    assert_eq!(final_stats.audio_count, 0);
    assert_eq!(final_stats.audio_bytes, 0);
    assert_eq!(final_stats.total_bytes, 0);

    // DTO serialization check for CachedAudioEntry
    let entry_json = serde_json::to_value(&entry1).expect("serialize CachedAudioEntry");
    assert_eq!(entry_json["cacheKey"], entry1.cache_key);
    assert_eq!(entry_json["trackKey"], entry1.track_key);
    let _roundtrip: CachedAudioEntry = serde_json::from_value(entry_json).unwrap();

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn cache_manager_auto_caches_remote_stream_in_background() {
    let dir = temp_test_dir("cache_bg");
    let src_file = dir.join("upstream.mp3");
    let payload = vec![0x5Au8; 16 * 1024];
    std::fs::write(&src_file, &payload).unwrap();

    // Serve via AudioProxy to simulate an upstream HTTP audio URL
    let proxy = AudioProxy::start().await.expect("start proxy");
    let upstream_url = proxy
        .register(src_file.to_string_lossy().to_string(), HashMap::new())
        .await;

    let cache = CacheManager::new(&dir).expect("init cache");
    let track = sample_track();
    cache.schedule_audio_cache(
        track.clone(),
        "320k".to_string(),
        "320k".to_string(),
        "wy".to_string(),
        upstream_url,
        HashMap::new(),
        512,
    );

    // Wait briefly for background caching to finish
    let mut cached = None;
    for _ in 0..40 {
        if let Some(hit) = cache.lookup_audio(&track, "320k") {
            cached = Some(hit);
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }

    let (cached_path, entry) = cached.expect("background audio cache should succeed");
    assert_eq!(entry.size_bytes, payload.len() as u64);
    assert_eq!(std::fs::read(&cached_path).unwrap(), payload);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn updater_semver_and_asset_selection_works() {
    assert_eq!(parse_semver_tuple("v0.1.2"), Some((0, 1, 2)));
    assert_eq!(parse_semver_tuple("1.2.3-beta.1"), Some((1, 2, 3)));
    assert!(is_newer_version("0.1.0", "0.1.1"));
    assert!(is_newer_version("v0.1.1", "v0.2.0"));
    assert!(!is_newer_version("0.1.2", "0.1.2"));
    assert!(!is_newer_version("0.1.2", "0.1.1"));

    let fake_release = serde_json::json!({
        "tag_name": "v0.1.2",
        "assets": [
            {
                "name": "Aria.exe",
                "browser_download_url": "https://github.com/Genlue/Aria/releases/download/v0.1.2/Aria.exe",
                "size": 8000000
            },
            {
                "name": "Aria_0.1.2_x64-setup.exe",
                "browser_download_url": "https://github.com/Genlue/Aria/releases/download/v0.1.2/Aria_0.1.2_x64-setup.exe",
                "size": 5200000
            }
        ]
    });
    let (name, url, size) = pick_best_installer_asset(&fake_release);
    assert_eq!(name.as_deref(), Some("Aria_0.1.2_x64-setup.exe"));
    assert_eq!(
        url.as_deref(),
        Some("https://github.com/Genlue/Aria/releases/download/v0.1.2/Aria_0.1.2_x64-setup.exe")
    );
    assert_eq!(size, 5200000);

    let info = UpdateInfo {
        current_version: "0.1.0".to_string(),
        latest_version: "0.1.2".to_string(),
        has_update: true,
        release_name: "Aria v0.1.2".to_string(),
        release_notes: "Fix audio sources".to_string(),
        published_at: "2026-11-20T00:00:00Z".to_string(),
        html_url: "https://github.com/Genlue/Aria/releases/tag/v0.1.2".to_string(),
        asset_name: name,
        download_url: url,
        asset_size: size,
    };
    let val = serde_json::to_value(&info).unwrap();
    assert_eq!(val["currentVersion"], "0.1.0");
    assert_eq!(val["latestVersion"], "0.1.2");
    assert_eq!(val["hasUpdate"], true);
    assert_eq!(val["assetName"], "Aria_0.1.2_x64-setup.exe");
    let decoded: UpdateInfo = serde_json::from_value(val).unwrap();
    assert_eq!(decoded, info);
}

#[test]
fn audio_magic_bytes_detection_distinguishes_audio_from_html() {
    use crate::commands::looks_like_audio_bytes;

    assert!(looks_like_audio_bytes(b"ID3\x03\x00\x00\x00\x00"));
    assert!(looks_like_audio_bytes(b"fLaC\x00\x00\x00\x22"));
    assert!(looks_like_audio_bytes(b"OggS\x00\x02\x00\x00"));
    assert!(looks_like_audio_bytes(b"\x00\x00\x00\x20ftypM4A "));
    assert!(looks_like_audio_bytes(b"\xff\xfb\x90\x64\x00\x00"));
    assert!(!looks_like_audio_bytes(b"<!DOCTYPE html><html></html>"));
    assert!(!looks_like_audio_bytes(b"{\"code\":404,\"msg\":\"err\"}"));
}

#[tokio::test]
async fn audio_probe_and_proxy_set_cookies_work_correctly() {
    use crate::commands::{execute_http_proxy, probe_audio_stream};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();

    let server = tokio::spawn(async move {
        for _ in 0..4 {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            tokio::spawn(async move {
                let mut buf = [0u8; 2048];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let path = req.lines().next().and_then(|l| l.split_whitespace().nth(1)).unwrap_or("/");
                let resp: Vec<u8> = match path {
                    "/audio.mp3" => {
                        let mut out = b"HTTP/1.1 206 Partial Content\r\nContent-Type: audio/mpeg\r\nContent-Range: bytes 0-15/4317292\r\nContent-Length: 16\r\nConnection: close\r\n\r\n".to_vec();
                        out.extend_from_slice(b"ID3\x03\x00\x00\x00\x00\x00\x00AUDIO!");
                        out
                    }
                    "/fake.mp3" => {
                        b"HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: 27\r\nConnection: close\r\n\r\n<!DOCTYPE html><html></html>".to_vec()
                    }
                    "/dead.mp3" => {
                        b"HTTP/1.1 522 Origin Connection Time-out\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec()
                    }
                    "/cookies" => {
                        b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nSet-Cookie: Hm_Iuvt_abc=12345; Path=/\r\nSet-Cookie: sid=xyz; Path=/\r\nContent-Length: 11\r\nConnection: close\r\n\r\n{\"ok\":true}".to_vec()
                    }
                    _ => b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
                };
                let _ = sock.write_all(&resp).await;
            });
        }
    });

    let client = reqwest::Client::builder().no_proxy().build().unwrap();

    let ok_res = probe_audio_stream(&client, &format!("http://127.0.0.1:{port}/audio.mp3"), None).await;
    assert!(ok_res.ok, "expected valid audio probe, got {:?}", ok_res);
    assert_eq!(ok_res.status_code, 206);
    assert_eq!(ok_res.total_bytes, 4_317_292);

    let html_res = probe_audio_stream(&client, &format!("http://127.0.0.1:{port}/fake.mp3"), None).await;
    assert!(!html_res.ok, "HTML page must be rejected by audio probe");

    let dead_res = probe_audio_stream(&client, &format!("http://127.0.0.1:{port}/dead.mp3"), None).await;
    assert!(!dead_res.ok, "HTTP 522 must be rejected by audio probe");
    assert_eq!(dead_res.status_code, 522);

    let proxy_res = execute_http_proxy(
        &client,
        ProxyHttpRequest {
            url: format!("http://127.0.0.1:{port}/cookies"),
            method: Some("GET".to_string()),
            headers: None,
            body: None,
            timeout_ms: Some(5000),
        },
    )
    .await
    .unwrap();
    assert_eq!(proxy_res.set_cookies.len(), 2);
    assert!(proxy_res.set_cookies.iter().any(|c| c.starts_with("Hm_Iuvt_abc=12345")));

    let _ = server.await;
}
