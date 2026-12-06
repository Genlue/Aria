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
        cache_kind: Some("library".to_string()),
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
            updated_at: 123,
            description: String::new(),
            cover_url: None,
            pinned: false,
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

    // 2. Live NetEase charts & hot playlists
    let charts = engine.get_charts("wy").await.expect("live NetEase charts");
    assert!(!charts.is_empty(), "expected non-empty NetEase charts");
    let hot_playlists = engine
        .get_hot_playlists("wy", 1, 12)
        .await
        .expect("live NetEase hot playlists");
    assert!(
        !hot_playlists.is_empty(),
        "expected non-empty NetEase hot playlists"
    );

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
    assert!(
        std::path::Path::new(&dl.file_path).starts_with(&dir),
        "test downloads must stay inside the temp data dir, not the real Music folder: {}",
        dl.file_path
    );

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
fn updater_github_web_fallback_parsers_work() {
    use crate::updater::{
        extract_tag_from_web_latest, is_no_releases_web_response, parse_expanded_assets_html,
        parse_human_byte_size, parse_releases_atom,
    };

    let json = r#"{"id":470194419,"tag_name":"v1.6.4","update_url":"/Genlue/Aria/releases/tag/v1.6.4"}"#;
    assert_eq!(
        extract_tag_from_web_latest(
            json,
            "https://github.com/Genlue/Aria/releases/tag/v1.6.4",
            "Genlue/Aria"
        )
        .as_deref(),
        Some("v1.6.4")
    );
    assert!(is_no_releases_web_response(
        r#"{"payload":{"releasesIndexRoute":{}}}"#,
        "https://github.com/octocat/Hello-World/releases"
    ));
    assert!(!is_no_releases_web_response(
        json,
        "https://github.com/Genlue/Aria/releases/tag/v1.6.4"
    ));

    let assets_html = r#"
    <ul>
      <li class="Box-row">
        <a href="/Genlue/Aria/releases/download/v1.6.4/Aria.exe"><span>Aria.exe</span></a>
        <span>sha256:8b5581</span>
        <span>13.2 MB</span>
      </li>
      <li class="Box-row">
        <a href="/Genlue/Aria/releases/download/v1.6.4/Aria_1.6.4_x64-setup.exe"><span>Aria_1.6.4_x64-setup.exe</span></a>
        <span>5.6 MB</span>
      </li>
    </ul>
    "#;
    let assets = parse_expanded_assets_html(assets_html, "Genlue/Aria");
    assert_eq!(assets.len(), 2);
    assert_eq!(assets[1].0, "Aria_1.6.4_x64-setup.exe");
    assert_eq!(
        assets[1].1,
        "https://github.com/Genlue/Aria/releases/download/v1.6.4/Aria_1.6.4_x64-setup.exe"
    );
    assert!(assets[1].2 > 5_000_000);
    assert_eq!(parse_human_byte_size("3 KB"), Some(3072));

    let atom = r#"
    <feed xmlns="http://www.w3.org/2005/Atom">
      <entry>
        <updated>2026-12-05T09:56:35Z</updated>
        <link rel="alternate" type="text/html" href="https://github.com/Genlue/Aria/releases/tag/v1.6.4"/>
        <title>Aria v1.6.4</title>
        <content type="html">&lt;p&gt;Fix updater &amp;amp; layout&lt;/p&gt;</content>
      </entry>
    </feed>
    "#;
    let entries = parse_releases_atom(atom, "Genlue/Aria");
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].tag_name, "v1.6.4");
    assert_eq!(entries[0].title, "Aria v1.6.4");
    assert_eq!(entries[0].notes, "Fix updater & layout");
    assert_eq!(entries[0].published_at, "2026-12-05T09:56:35Z");
}

#[test]
fn audio_magic_bytes_detection_distinguishes_audio_from_html() {
    use crate::http_utils::looks_like_audio_bytes;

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
    use crate::http_utils::{execute_http_proxy, probe_audio_stream};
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

#[test]
fn bilingual_lyric_extractors_handle_kugou_krc_and_kuwo_interleaved() {
    use base64::Engine as _;
    use crate::sources::kugou::parse_krc_text;
    use crate::sources::kuwo::parse_kuwo_lrclist;

    let lang_json = serde_json::json!({
        "content": [
            {
                "type": 1,
                "lyricContent": [
                    [" "],
                    ["如果这一切都是梦"],
                    ["至今仍能梦见你"]
                ]
            }
        ],
        "version": 1
    });
    let lang_b64 = base64::engine::general_purpose::STANDARD.encode(lang_json.to_string().as_bytes());
    let krc = format!(
        "[language:{lang_b64}]\n[0,500]<0,500,0>Lemon\n[1540,1340]<0,300,0>夢<300,300,0>ならば\n[6880,3000]<0,500,0>未だに\n"
    );
    let parsed_krc = parse_krc_text(&krc).expect("parse krc text");
    assert!(parsed_krc.lyric.contains("[00:01.54]夢ならば"));
    let tlyric = parsed_krc.tlyric.expect("expected krc tlyric");
    assert!(tlyric.contains("[00:01.54]如果这一切都是梦"));
    assert!(tlyric.contains("[00:06.88]至今仍能梦见你"));
    assert!(!tlyric.contains("[00:00.00]"));

    let kw_entries = vec![
        (0.0, "Lemon - 米津玄師".to_string()),
        (0.53, "   ".to_string()),
        (0.53, "词：米津玄師".to_string()),
        (1.54, "   ".to_string()),
        (1.54, "夢ならば".to_string()),
        (2.88, "如果只是一场梦".to_string()),
        (2.88, "どれほどよかったでしょう".to_string()),
        (6.88, "那该有多好".to_string()),
        (6.88, "未だにあなたのことを夢にみる".to_string()),
        (12.41, "你依旧出现在我梦里".to_string()),
    ];
    let parsed_kw = parse_kuwo_lrclist(&kw_entries);
    assert!(parsed_kw.lyric.contains("[00:01.54]夢ならば"));
    assert!(!parsed_kw.lyric.contains("如果只是一场梦"));
    let kw_t = parsed_kw.tlyric.expect("expected kuwo tlyric");
    assert!(kw_t.contains("[00:01.54]如果只是一场梦"));
    assert!(kw_t.contains("[00:02.88]那该有多好"));
    assert!(kw_t.contains("[00:06.88]你依旧出现在我梦里"));
}

#[tokio::test]
async fn live_qq_and_netease_return_bilingual_translations() {
    let engine = MusicEngine::new().expect("create music engine");

    let qq_lemon = Track {
        id: "000akynZ2Rbro5".to_string(),
        source: "tx".to_string(),
        name: "Lemon".to_string(),
        artist: "米津玄師".to_string(),
        album: "Lemon".to_string(),
        duration_ms: 255_000,
        cover_url: None,
        qualities: vec!["320k".to_string()],
        extra: serde_json::json!({ "songmid": "000akynZ2Rbro5" }),
    };
    let qq_lyric = engine.get_lyric(&qq_lemon).await.expect("QQ Lemon lyric");
    assert!(!qq_lyric.lyric.trim().is_empty());
    assert!(
        qq_lyric
            .tlyric
            .as_deref()
            .is_some_and(|t| t.contains("如果只是一场梦")),
        "expected QQ Lemon tlyric, got {:?}",
        qq_lyric.tlyric
    );

    let wy_lemon = Track {
        id: "536622304".to_string(),
        source: "wy".to_string(),
        name: "Lemon".to_string(),
        artist: "米津玄師".to_string(),
        album: "Lemon".to_string(),
        duration_ms: 255_000,
        cover_url: None,
        qualities: vec!["320k".to_string()],
        extra: serde_json::Value::Null,
    };
    let wy_lyric = engine.get_lyric(&wy_lemon).await.expect("NetEase Lemon lyric");
    assert!(!wy_lyric.lyric.trim().is_empty());
    assert!(
        wy_lyric
            .tlyric
            .as_deref()
            .is_some_and(|t| t.contains("梦境")),
        "expected NetEase Lemon tlyric, got {:?}",
        wy_lyric.tlyric
    );
}

#[test]
fn multi_lx_sources_reorder_and_replace_library_track_work() {
    let dir = temp_test_dir("multi_lx");
    let storage = Storage::new_in_dir(dir.clone()).expect("init storage");

    let s1 = storage.import_lx_source("// @name S1\n", None).unwrap();
    let s2 = storage.import_lx_source("// @name S2\n", None).unwrap();
    let s3 = storage.import_lx_source("// @name S3\n", None).unwrap();

    let active = storage
        .set_active_lx_sources(vec![s2.id.clone(), s1.id.clone()])
        .unwrap();
    assert_eq!(active, vec![s2.id.clone(), s1.id.clone()]);
    assert_eq!(
        storage.get_settings().effective_lx_source_ids(),
        vec![s2.id.clone(), s1.id.clone()]
    );
    assert_eq!(
        storage.get_settings().active_lx_source_id.as_deref(),
        Some(s2.id.as_str())
    );

    let reordered = storage
        .reorder_lx_sources(vec![s3.id.clone(), s1.id.clone(), s2.id.clone()])
        .unwrap();
    assert_eq!(
        reordered.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
        vec![s3.id.as_str(), s1.id.as_str(), s2.id.as_str()]
    );
    // Active IDs should align with the new source order
    assert_eq!(
        storage.get_settings().effective_lx_source_ids(),
        vec![s1.id.clone(), s2.id.clone()]
    );

    // Promote s3 (previously disabled) to primary source: must become #1 and enabled, keeping s1 & s2 as backups
    let after_primary = storage.set_primary_lx_source(&s3.id).unwrap();
    assert_eq!(after_primary[0].id, s3.id);
    assert!(after_primary[0].enabled);
    assert_eq!(
        storage.get_settings().active_lx_source_id.as_deref(),
        Some(s3.id.as_str())
    );
    assert_eq!(
        storage.get_settings().effective_lx_source_ids(),
        vec![s3.id.clone(), s1.id.clone(), s2.id.clone()]
    );

    // Replace track across favorites and playlists with deduplication
    let old_track = sample_track();
    let mut replacement = sample_track();
    replacement.source = "tx".to_string();
    replacement.id = "001ABC".to_string();

    storage.toggle_favorite(old_track.clone()).unwrap();
    let pl = storage.create_playlist("Mix".to_string()).unwrap();
    storage.add_to_playlist(&pl.id, replacement.clone()).unwrap();
    storage.add_to_playlist(&pl.id, old_track.clone()).unwrap();

    let updated = storage
        .replace_library_track(&old_track.id, &old_track.source, replacement.clone())
        .unwrap();
    assert_eq!(updated.favorites.len(), 1);
    assert_eq!(updated.favorites[0].source, "tx");
    assert_eq!(updated.favorites[0].id, "001ABC");
    // Playlist already had replacement, so old_track is removed without duplicating replacement
    assert_eq!(updated.playlists[0].tracks.len(), 1);
    assert_eq!(updated.playlists[0].tracks[0].source, "tx");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cache_protects_library_tracks_on_eviction_and_scoped_clear() {
    use std::collections::HashSet;

    let dir = temp_test_dir("cache_protect");
    let cache = CacheManager::new(&dir).expect("init cache");

    let fav_track = sample_track();
    let mut non_fav = sample_track();
    non_fav.id = "777888".to_string();

    let mut protected = HashSet::new();
    protected.insert(make_track_key(&fav_track));
    cache.set_protected_library_keys(protected.clone());

    let bytes = vec![0x11u8; 60 * 1024];
    cache
        .store_audio_bytes_sync(fav_track.clone(), "320k", "320k", "wy", "mp3", &bytes, 0)
        .unwrap();
    // Make non_fav newer in last_accessed_at so normal LRU without protection would evict fav_track first
    std::thread::sleep(std::time::Duration::from_millis(1100));
    cache
        .store_audio_bytes_sync(non_fav.clone(), "320k", "320k", "wy", "mp3", &bytes, 0)
        .unwrap();

    // Limit 80 KB: fav_track must survive even though it's older!
    cache.evict_to_limit(80 * 1024);
    assert!(cache.has_audio_cached(&fav_track, "320k"));
    assert!(!cache.has_audio_cached(&non_fav, "320k"));

    // Store non_fav again and test clear_with_protected
    cache
        .store_audio_bytes_sync(non_fav.clone(), "320k", "320k", "wy", "mp3", &bytes, 0)
        .unwrap();
    cache
        .clear_with_protected("audio", Some(&protected))
        .unwrap();
    assert!(cache.has_audio_cached(&fav_track, "320k"));
    assert!(!cache.has_audio_cached(&non_fav, "320k"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn backup_bundle_serialization_and_webdav_settings_backwards_compat() {
    use crate::backup::{build_bundle, inspect_bundle, parse_bundle};
    use crate::models::BackupScopeSelection;

    // Legacy AppSettings JSON without WebDAV fields must deserialize cleanly with Jianguoyun defaults
    let legacy_json = r#"{"defaultSource":"wy","quality":"flac","themeMode":"light"}"#;
    let parsed_settings: AppSettings = serde_json::from_str(legacy_json).expect("legacy settings");
    assert_eq!(parsed_settings.quality, "flac");
    assert_eq!(parsed_settings.webdav_url, "https://dav.jianguoyun.com/dav/");
    assert_eq!(parsed_settings.webdav_remote_path, "Aria/aria-backup.json");
    assert!(parsed_settings.webdav_username.is_empty());
    assert!(parsed_settings.webdav_last_sync_at.is_none());

    let dir = temp_test_dir("backup_ser");
    let storage = Storage::new_in_dir(dir.clone()).expect("init storage");
    let mut settings = storage.get_settings();
    settings.webdav_username = "user@example.com".to_string();
    settings.webdav_password = "app-secret-password".to_string();
    settings.webdav_last_sync_at = Some(1_700_000_000);
    storage.save_settings(settings).unwrap();

    let s1 = storage
        .import_lx_source("// @name SourceOne\nconsole.log(1);", None)
        .unwrap();
    storage.set_active_lx_sources(vec![s1.id.clone()]).unwrap();
    storage.toggle_favorite(sample_track()).unwrap();
    let pl = storage.create_playlist("开车歌单".to_string()).unwrap();
    storage.add_to_playlist(&pl.id, sample_track()).unwrap();
    storage
        .update_playlist(&pl.id, pl.name.clone(), None, None, Some(true))
        .unwrap();

    // Export excluding credentials
    let scopes_all = BackupScopeSelection::default();
    let bundle_no_cred = build_bundle(&storage, &scopes_all, false).expect("build bundle");
    let raw_no_cred = serde_json::to_string(&bundle_no_cred).unwrap();
    let reparsed = parse_bundle(&raw_no_cred).unwrap();
    let inspect = inspect_bundle(&reparsed);
    assert_eq!(inspect.format, "aria-backup");
    assert!(inspect.has_sources && inspect.sources_count == 1);
    assert!(inspect.has_settings && !inspect.has_webdav_credentials);
    assert!(inspect.has_playlists && inspect.playlists_count == 1 && inspect.playlist_tracks_count == 1);
    assert!(inspect.has_quick_playlists && inspect.quick_playlists_count == 1);
    assert!(inspect.has_favorites && inspect.favorites_count == 1);

    // Export including credentials
    let bundle_with_cred = build_bundle(&storage, &scopes_all, true).expect("build with cred");
    let inspect_cred = inspect_bundle(&bundle_with_cred);
    assert!(inspect_cred.has_webdav_credentials);
    assert_eq!(
        bundle_with_cred.settings.as_ref().unwrap().webdav_password,
        "app-secret-password"
    );

    // Partial export: only favorites
    let scopes_fav_only = BackupScopeSelection {
        sources: false,
        settings: false,
        playlists: false,
        quick_playlists: false,
        favorites: true,
    };
    let fav_bundle = build_bundle(&storage, &scopes_fav_only, false).unwrap();
    assert!(fav_bundle.lx_sources.is_none());
    assert!(fav_bundle.settings.is_none());
    assert!(fav_bundle.playlists.is_none());
    assert_eq!(fav_bundle.favorites.as_ref().unwrap().len(), 1);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn backup_import_merge_vs_replace_and_lx_source_restoration() {
    use crate::backup::{apply_bundle, build_bundle, export_to_file, import_from_file};
    use crate::models::{BackupImportMode, BackupScopeSelection};

    let src_dir = temp_test_dir("backup_src");
    let dst_dir = temp_test_dir("backup_dst");
    let export_path = src_dir.join("nested").join("aria-backup.json");

    let src_storage = Storage::new_in_dir(src_dir.clone()).expect("src storage");
    let dst_storage = Storage::new_in_dir(dst_dir.clone()).expect("dst storage");

    // Populate source storage
    let script_a = "// @name Alpha\n// @version 1.0\nwindow.lx.on('request', () => 'a');";
    let script_b = "// @name Beta\n// @version 2.0\nwindow.lx.on('request', () => 'b');";
    let sa = src_storage.import_lx_source(script_a, None).unwrap();
    let sb = src_storage.import_lx_source(script_b, None).unwrap();
    // Make Beta primary, Alpha backup
    src_storage
        .set_active_lx_sources(vec![sb.id.clone(), sa.id.clone()])
        .unwrap();

    let t1 = sample_track();
    let mut t2 = sample_track();
    t2.id = "999001".to_string();
    t2.name = "夜曲".to_string();

    src_storage.toggle_favorite(t1.clone()).unwrap();
    src_storage.toggle_favorite(t2.clone()).unwrap();
    let pl_src = src_storage.create_playlist("Night".to_string()).unwrap();
    src_storage.add_to_playlist(&pl_src.id, t1.clone()).unwrap();
    src_storage.add_to_playlist(&pl_src.id, t2.clone()).unwrap();

    let mut src_settings = src_storage.get_settings();
    src_settings.quality = "flac".to_string();
    src_settings.theme_mode = "light".to_string();
    src_settings.webdav_username = String::new();
    src_settings.webdav_password = String::new();
    src_storage.save_settings(src_settings).unwrap();

    // Populate destination storage with pre-existing data & WebDAV credentials
    let mut t3 = sample_track();
    t3.id = "888002".to_string();
    t3.name = "稻香".to_string();
    dst_storage.toggle_favorite(t1.clone()).unwrap(); // overlaps with t1
    dst_storage.toggle_favorite(t3.clone()).unwrap(); // unique to dst
    let pl_dst = dst_storage.create_playlist("Night".to_string()).unwrap();
    dst_storage.add_to_playlist(&pl_dst.id, t3.clone()).unwrap();
    // Pre-import identical script_a under a different UUID to test script-content dedup in Merge mode
    let dst_sa = dst_storage.import_lx_source(script_a, None).unwrap();
    dst_storage.set_active_lx_sources(vec![dst_sa.id.clone()]).unwrap();

    let mut dst_settings = dst_storage.get_settings();
    dst_settings.webdav_username = "keepme@jianguoyun.com".to_string();
    dst_settings.webdav_password = "keep-app-password".to_string();
    dst_storage.save_settings(dst_settings).unwrap();

    // Export to file on disk
    let all_scopes = BackupScopeSelection::default();
    export_to_file(
        &src_storage,
        export_path.to_str().unwrap(),
        &all_scopes,
        false,
    )
    .expect("export to file");

    // 1. Merge mode import into dst_storage
    let merge_summary = import_from_file(
        &dst_storage,
        export_path.to_str().unwrap(),
        &all_scopes,
        BackupImportMode::Merge,
        true,
    )
    .expect("merge import");

    // Favorites merged & deduplicated: t1, t3, t2 => 3 total, 1 newly imported (t2)
    assert_eq!(merge_summary.imported_favorites, 1);
    assert_eq!(merge_summary.total_favorites, 3);
    // Playlist "Night" matched by name and merged: t3 + t1 + t2 => 3 tracks in 1 playlist
    assert_eq!(merge_summary.total_playlists, 1);
    assert_eq!(merge_summary.library.playlists[0].tracks.len(), 3);
    // LX sources merged without duplicating script_a: dst_sa + sb => 2 total, 1 added
    assert_eq!(merge_summary.imported_sources, 1);
    assert_eq!(merge_summary.total_sources, 2);
    // Settings applied while preserving dst's WebDAV credentials
    assert!(merge_summary.applied_settings);
    assert_eq!(merge_summary.library.settings.quality, "flac");
    assert_eq!(merge_summary.library.settings.theme_mode, "light");
    assert_eq!(
        merge_summary.library.settings.webdav_username,
        "keepme@jianguoyun.com"
    );
    assert_eq!(
        merge_summary.library.settings.webdav_password,
        "keep-app-password"
    );

    // 2. Replace mode import (sources + favorites only, leaving settings untouched)
    let partial_scopes = BackupScopeSelection {
        sources: true,
        settings: false,
        playlists: false,
        quick_playlists: false,
        favorites: true,
    };
    let bundle = build_bundle(&src_storage, &all_scopes, false).unwrap();
    let replace_summary = apply_bundle(
        &dst_storage,
        &bundle,
        &partial_scopes,
        BackupImportMode::Replace,
        true,
    )
    .expect("replace import");

    assert_eq!(replace_summary.total_favorites, 2);
    assert_eq!(replace_summary.total_sources, 2);
    assert!(!replace_summary.applied_settings);
    // Active LX source order restored from backup: Beta (sb) primary, Alpha (sa) backup
    assert_eq!(
        replace_summary.library.settings.effective_lx_source_ids(),
        vec![sb.id.clone(), sa.id.clone()]
    );
    assert_eq!(
        dst_storage.get_lx_source_script(&sb.id).unwrap(),
        script_b
    );
    assert_eq!(
        dst_storage.get_lx_source_script(&sa.id).unwrap(),
        script_a
    );

    let _ = std::fs::remove_dir_all(&src_dir);
    let _ = std::fs::remove_dir_all(&dst_dir);
}

#[test]
fn backup_quick_playlists_scope_sync_merge_and_replace() {
    use crate::backup::{apply_bundle, build_bundle, inspect_bundle};
    use crate::models::{BackupImportMode, BackupScopeSelection};

    let src_dir = temp_test_dir("quick_sync_src");
    let dst_dir = temp_test_dir("quick_sync_dst");
    let src_storage = Storage::new_in_dir(src_dir.clone()).expect("src storage");
    let dst_storage = Storage::new_in_dir(dst_dir.clone()).expect("dst storage");

    let t1 = sample_track();
    let mut t2 = sample_track();
    t2.id = "quick_t2".to_string();
    t2.name = "七里香".to_string();

    let pl_pinned = src_storage.create_playlist("通勤快捷".to_string()).unwrap();
    src_storage.add_to_playlist(&pl_pinned.id, t1.clone()).unwrap();
    src_storage
        .update_playlist(&pl_pinned.id, pl_pinned.name.clone(), None, None, Some(true))
        .unwrap();

    let pl_normal = src_storage.create_playlist("普通归档".to_string()).unwrap();
    src_storage.add_to_playlist(&pl_normal.id, t2.clone()).unwrap();

    // Destination already has "通勤快捷" unpinned and "本地快捷" pinned
    let dst_existing = dst_storage.create_playlist("通勤快捷".to_string()).unwrap();
    dst_storage.add_to_playlist(&dst_existing.id, t2.clone()).unwrap();
    let dst_other = dst_storage.create_playlist("本地快捷".to_string()).unwrap();
    dst_storage
        .update_playlist(&dst_other.id, dst_other.name.clone(), None, None, Some(true))
        .unwrap();

    // Export quick_playlists ONLY
    let quick_only_scopes = BackupScopeSelection {
        sources: false,
        settings: false,
        playlists: false,
        quick_playlists: true,
        favorites: false,
    };
    let bundle = build_bundle(&src_storage, &quick_only_scopes, false).expect("build quick only");
    assert!(bundle.playlists.is_none());
    assert_eq!(bundle.quick_playlists.as_ref().unwrap().len(), 1);

    let inspect = inspect_bundle(&bundle);
    assert!(inspect.has_quick_playlists);
    assert_eq!(inspect.quick_playlists_count, 1);
    assert!(!inspect.has_playlists);

    // Merge quick playlists: "通勤快捷" becomes pinned and keeps t2 + gains t1; "本地快捷" stays pinned
    let merge_summary = apply_bundle(
        &dst_storage,
        &bundle,
        &quick_only_scopes,
        BackupImportMode::Merge,
        true,
    )
    .expect("merge quick");
    assert_eq!(merge_summary.total_quick_playlists, 2);
    assert_eq!(merge_summary.total_playlists, 2);
    let merged_commute = merge_summary
        .library
        .playlists
        .iter()
        .find(|p| p.name == "通勤快捷")
        .unwrap();
    assert!(merged_commute.pinned);
    assert_eq!(merged_commute.tracks.len(), 2);

    // Replace quick playlists ONLY: unpins "本地快捷", keeps "通勤快捷" pinned, preserves all playlists
    let replace_summary = apply_bundle(
        &dst_storage,
        &bundle,
        &quick_only_scopes,
        BackupImportMode::Replace,
        true,
    )
    .expect("replace quick");
    assert_eq!(replace_summary.total_quick_playlists, 1);
    assert_eq!(replace_summary.total_playlists, 2);
    assert!(
        replace_summary
            .library
            .playlists
            .iter()
            .find(|p| p.name == "通勤快捷")
            .unwrap()
            .pinned
    );
    assert!(
        !replace_summary
            .library
            .playlists
            .iter()
            .find(|p| p.name == "本地快捷")
            .unwrap()
            .pinned
    );

    let _ = std::fs::remove_dir_all(&src_dir);
    let _ = std::fs::remove_dir_all(&dst_dir);
}

#[test]
fn webdav_url_normalization_and_error_mapping() {
    use crate::backup::{map_webdav_status, normalize_webdav_urls};

    let (base, parents, file_url) =
        normalize_webdav_urls("https://dav.jianguoyun.com/dav/", "/Aria/云端备份/aria backup.json")
            .expect("normalize webdav");
    assert_eq!(base, "https://dav.jianguoyun.com/dav");
    assert_eq!(
        parents,
        vec![
            "https://dav.jianguoyun.com/dav/Aria/".to_string(),
            "https://dav.jianguoyun.com/dav/Aria/%E4%BA%91%E7%AB%AF%E5%A4%87%E4%BB%BD/".to_string(),
        ]
    );
    assert_eq!(
        file_url,
        "https://dav.jianguoyun.com/dav/Aria/%E4%BA%91%E7%AB%AF%E5%A4%87%E4%BB%BD/aria%20backup.json"
    );

    assert!(normalize_webdav_urls("https://dav.jianguoyun.com/dav/", "../secret.json").is_err());
    assert!(normalize_webdav_urls("ftp://dav.jianguoyun.com/dav/", "a.json").is_err());

    let msg_401 = map_webdav_status(reqwest::StatusCode::UNAUTHORIZED, "上传");
    assert!(msg_401.contains("401") && msg_401.contains("应用专用密码"));
    let msg_403 = map_webdav_status(reqwest::StatusCode::FORBIDDEN, "上传");
    assert!(msg_403.contains("403"));
    let msg_409 = map_webdav_status(reqwest::StatusCode::CONFLICT, "上传");
    assert!(msg_409.contains("409"));
}

#[test]
fn storage_cli_batch_and_organization_operations() {
    let dir = temp_test_dir("cli_storage");
    let storage = Storage::new_in_dir(dir.clone()).expect("init storage");

    let mut t1 = sample_track();
    t1.name = "晴天".to_string();
    t1.artist = "周杰伦".to_string();

    let mut t2 = sample_track();
    t2.id = "999001".to_string();
    t2.source = "tx".to_string();
    t2.name = "夜曲".to_string();
    t2.artist = "周杰伦".to_string();

    let mut t3 = sample_track();
    t3.id = "888002".to_string();
    t3.source = "kw".to_string();
    t3.name = "江南".to_string();
    t3.artist = "林俊杰".to_string();

    // Idempotent batch add/remove favorites
    let (added, skipped, total) = storage
        .add_favorites(vec![t1.clone(), t2.clone(), t1.clone()])
        .unwrap();
    assert_eq!((added, skipped, total), (2, 1, 2));

    let (added2, skipped2, total2) = storage.add_favorites(vec![t2.clone(), t3.clone()]).unwrap();
    assert_eq!((added2, skipped2, total2), (1, 1, 3));

    // Create + resolve by name + rename + batch add + sort
    let pl = storage.create_playlist("华语精选".to_string()).unwrap();
    assert_eq!(storage.resolve_playlist("华语精选").unwrap().id, pl.id);
    let renamed = storage
        .rename_playlist("华语精选", "周杰伦 & 林俊杰".to_string())
        .unwrap();
    assert_eq!(renamed.name, "周杰伦 & 林俊杰");

    // Copy & move from favorites -> playlist
    let mv = storage
        .copy_or_move_tracks(
            "favorites",
            "周杰伦 & 林俊杰",
            &["wy:5257138".to_string(), "kw:888002".to_string()],
            true,
            false,
        )
        .unwrap();
    assert_eq!(mv.copied, 2);
    assert_eq!(mv.removed_from_source, 2);
    assert_eq!(storage.get_library().favorites.len(), 1);

    let sorted = storage
        .sort_playlist("周杰伦 & 林俊杰", "artist", false)
        .unwrap();
    assert_eq!(sorted.tracks[0].artist, "周杰伦");
    assert_eq!(sorted.tracks[1].artist, "林俊杰");

    let matches = storage.find_tracks_in_library("夜曲", "favorites");
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].location, "favorites");

    let (removed, fav_total) = storage
        .remove_favorites(&["tx:999001".to_string()])
        .unwrap();
    assert_eq!((removed, fav_total), (1, 0));

    let deleted = storage.delete_playlist_by_ref("周杰伦 & 林俊杰").unwrap();
    assert_eq!(deleted.id, pl.id);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ipc_server_roundtrip_emits_events_and_cleans_up() {
    use std::sync::{Arc, Mutex, RwLock};
    use crate::ipc::{connect_if_running, read_discovery_file, EventEmitter, IpcClient, IpcDiscoveryInfo, IpcServer};
    use crate::models::PlayerRuntimeStatus;

    let dir = temp_test_dir("ipc_roundtrip");
    let storage = Storage::new_in_dir(dir.clone()).expect("init storage");
    let cache = CacheManager::new(&dir).expect("init cache");
    let music_engine = MusicEngine::new().expect("init music engine");
    let player_status = Arc::new(RwLock::new(PlayerRuntimeStatus {
        playing: true,
        current_track: Some(sample_track()),
        position_ms: 12_345,
        duration_ms: 319_000,
        queue_length: 5,
        queue_index: Some(0),
        play_mode: "loop_list".to_string(),
        updated_at: 100,
    }));

    let emitted = Arc::new(Mutex::new(Vec::<(String, serde_json::Value)>::new()));
    let emitted_ref = emitted.clone();
    let emitter: EventEmitter = Arc::new(move |ev, payload| {
        emitted_ref.lock().unwrap().push((ev.to_string(), payload));
    });

    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let server = IpcServer::start(
            storage.clone(),
            cache,
            music_engine,
            player_status,
            emitter,
        )
        .await
        .expect("start IPC server");

        let client = connect_if_running(&dir)
            .await
            .expect("discover running IPC server");

        // Rejects wrong token
        let bad_client = IpcClient::new(IpcDiscoveryInfo {
            token: "wrong-token".to_string(),
            ..server.info().clone()
        })
        .unwrap();
        assert!(bad_client.health().await.is_err());

        // Create playlist & add track via RPC
        let created = client
            .call("playlist.create", serde_json::json!({ "name": "AI 分类歌单" }))
            .await
            .expect("create playlist via IPC");
        let pid = created["id"].as_str().unwrap().to_string();

        let add_res = client
            .call(
                "playlist.add",
                serde_json::json!({
                    "playlist": pid,
                    "tracks": [sample_track()],
                }),
            )
            .await
            .expect("add track via IPC");
        assert_eq!(add_res["added"], 1);
        assert_eq!(storage.resolve_playlist("AI 分类歌单").unwrap().tracks.len(), 1);

        // Check player.status RPC
        let st = client
            .call("player.status", serde_json::json!({}))
            .await
            .expect("player.status via IPC");
        assert_eq!(st["playing"], true);
        assert_eq!(st["currentTrack"]["name"], "屋顶");

        // Check window.focus RPC
        let focus_res = client
            .call("window.focus", serde_json::json!({}))
            .await
            .expect("window.focus via IPC");
        assert_eq!(focus_res["focused"], true);

        // Verify live UI sync events were emitted
        let events = emitted.lock().unwrap();
        assert!(events.iter().any(|(name, _)| name == "library-updated"));
        assert!(events.iter().any(|(name, _)| name == "window-focus"));

        server.cleanup();
        assert!(read_discovery_file(&dir).is_none());
    });

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn storage_playlist_extended_operations_roundtrip() {
    let dir = temp_test_dir("playlist_extended");
    let storage = Storage::new_in_dir(dir.clone()).expect("init storage");

    let mut t1 = sample_track();
    t1.id = "1".to_string();
    t1.name = "Alpha".to_string();

    let mut t2 = sample_track();
    t2.id = "2".to_string();
    t2.name = "Beta".to_string();

    let mut t3 = sample_track();
    t3.id = "3".to_string();
    t3.name = "Gamma".to_string();

    let pl = storage
        .create_playlist_with_meta(
            "初始歌单".to_string(),
            Some("夜晚编程精选".to_string()),
            Some("https://example.com/cover.jpg".to_string()),
            true,
            vec![t1.clone(), t2.clone(), t3.clone(), t1.clone()],
        )
        .expect("create playlist with meta");
    assert_eq!(pl.name, "初始歌单");
    assert_eq!(pl.description, "夜晚编程精选");
    assert_eq!(pl.cover_url.as_deref(), Some("https://example.com/cover.jpg"));
    assert!(pl.pinned);
    assert_eq!(pl.tracks.len(), 3); // deduplicated

    // Update playlist metadata
    let updated = storage
        .update_playlist(
            &pl.id,
            "重命名后的歌单".to_string(),
            Some("更新后的简介".to_string()),
            Some(String::new()), // clear cover
            Some(false),
        )
        .expect("update playlist");
    assert_eq!(updated.name, "重命名后的歌单");
    assert_eq!(updated.description, "更新后的简介");
    assert_eq!(updated.cover_url, None);
    assert!(!updated.pinned);

    // Move track positions
    let moved = storage
        .move_playlist_track(&pl.id, "wy:3", "top")
        .expect("move track to top");
    assert_eq!(moved.tracks[0].id, "3");
    assert_eq!(moved.tracks[1].id, "1");
    assert_eq!(moved.tracks[2].id, "2");

    // Reverse sort
    let reversed = storage
        .sort_playlist(&pl.id, "reverse", false)
        .expect("reverse playlist tracks");
    assert_eq!(reversed.tracks[0].id, "2");
    assert_eq!(reversed.tracks[1].id, "1");
    assert_eq!(reversed.tracks[2].id, "3");

    // Duplicate playlist
    let dup = storage
        .duplicate_playlist(&pl.id, None)
        .expect("duplicate playlist");
    assert_eq!(dup.name, "重命名后的歌单 (副本)");
    assert_eq!(dup.tracks.len(), 3);

    // Reorder playlists
    let reordered = storage
        .reorder_playlists(vec![dup.id.clone(), pl.id.clone()])
        .expect("reorder playlists");
    assert_eq!(reordered[0].id, dup.id);
    assert_eq!(reordered[1].id, pl.id);

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn library_download_cache_is_independent_unlimited_song_file_and_prunes_on_unfavorite() {
    let dir = temp_test_dir("library_download_cache");
    let storage = Storage::new_in_dir(dir.clone()).expect("init storage");
    let cache = CacheManager::new(&dir).expect("init cache");

    let mut fav_track = sample_track();
    fav_track.id = "1001".to_string();
    fav_track.name = "晴天".to_string();
    fav_track.artist = "周杰伦".to_string();

    let mut pl_track = sample_track();
    pl_track.id = "1002".to_string();
    pl_track.name = "江南".to_string();
    pl_track.artist = "林俊杰".to_string();

    let mut normal_track = sample_track();
    normal_track.id = "1003".to_string();
    normal_track.name = "普通试听曲目".to_string();
    normal_track.artist = "歌手C".to_string();

    // Add fav_track to favorites, pl_track to a playlist
    assert!(storage.toggle_favorite(fav_track.clone()).unwrap());
    let pl = storage.create_playlist("精选歌单".to_string()).unwrap();
    storage.add_to_playlist(&pl.id, pl_track.clone()).unwrap();

    let active_keys = storage.protected_library_track_keys();
    cache.set_protected_library_keys(active_keys.clone());

    // 1. Store fav_track directly into library download cache (100 KB song file)
    let fav_bytes = vec![0x11u8; 100 * 1024];
    let fav_entry = cache
        .store_library_audio_bytes_sync(
            fav_track.clone(),
            "flac",
            "flac",
            "wy",
            "flac",
            &fav_bytes,
        )
        .expect("store library audio");
    assert_eq!(fav_entry.file_name, "周杰伦 - 晴天.flac");
    assert!(cache.library_download_dir().join("周杰伦 - 晴天.flac").exists());

    // 2. Put pl_track in regular cache first, then promote it to library download cache
    let pl_bytes = vec![0x22u8; 64 * 1024];
    cache
        .store_audio_bytes_sync(pl_track.clone(), "320k", "320k", "wy", "mp3", &pl_bytes, 0)
        .expect("store regular cache");
    let promoted = cache
        .promote_from_regular_cache(&pl_track)
        .expect("promote should succeed");
    assert_eq!(promoted.file_name, "林俊杰 - 江南.mp3");
    assert!(cache.library_download_dir().join("林俊杰 - 江南.mp3").exists());

    // 3. Put normal_track in regular cache and trigger strict LRU eviction (10 KB) + clear("all")
    let normal_bytes = vec![0x33u8; 80 * 1024];
    cache
        .store_audio_bytes_sync(normal_track.clone(), "320k", "320k", "wy", "mp3", &normal_bytes, 0)
        .expect("store normal cache");

    // Evicting regular cache to 10 KB must NOT touch library download cache!
    cache.evict_to_limit(10 * 1024);
    assert!(cache.has_library_audio(&fav_track));
    assert!(cache.has_library_audio(&pl_track));

    // Clearing all regular cache must NOT touch library download cache!
    cache.clear("all").expect("clear regular cache");
    let stats = cache.get_stats_full(true, 1024, true);
    assert_eq!(stats.audio_count, 0);
    assert_eq!(stats.library_download_count, 2);
    assert_eq!(stats.library_download_bytes, (100 + 64) * 1024);

    // 4. Reload from disk and verify direct song file lookup works without re-parsing
    let reloaded = CacheManager::new(&dir).expect("reload cache");
    let (hit_path, hit_entry) = reloaded
        .lookup_library_audio(&fav_track)
        .expect("library audio hit after restart");
    assert_eq!(hit_path, reloaded.library_download_dir().join("周杰伦 - 晴天.flac"));
    assert_eq!(std::fs::read(&hit_path).unwrap(), fav_bytes);
    assert!(hit_entry.play_count >= 2);

    // 5. Unfavorite fav_track -> prune removes its song file, while pl_track stays!
    assert!(!storage.toggle_favorite(fav_track.clone()).unwrap());
    let updated_keys = storage.protected_library_track_keys();
    reloaded.set_protected_library_keys(updated_keys.clone());
    let pruned = reloaded.prune_library_downloads(&updated_keys);
    assert_eq!(pruned, 1);
    assert!(!reloaded.has_library_audio(&fav_track));
    assert!(!reloaded.library_download_dir().join("周杰伦 - 晴天.flac").exists());
    assert!(reloaded.has_library_audio(&pl_track));
    assert!(reloaded.library_download_dir().join("林俊杰 - 江南.mp3").exists());

    // 6. Remove pl_track from playlist -> prune removes its song file too!
    storage
        .remove_from_playlist(&pl.id, &pl_track.id, &pl_track.source)
        .unwrap();
    let final_keys = storage.protected_library_track_keys();
    let pruned2 = reloaded.prune_library_downloads(&final_keys);
    assert_eq!(pruned2, 1);
    assert!(!reloaded.has_library_audio(&pl_track));
    assert_eq!(reloaded.get_stats_full(true, 1024, true).library_download_count, 0);

    // 7. Verify AppSettings defaults & camelCase roundtrip for new settings
    let decoded_settings: AppSettings = serde_json::from_str("{}").expect("default settings");
    assert!(!decoded_settings.library_download_cache_enabled);
    assert_eq!(decoded_settings.favorites_sort, "added_desc");
    assert_eq!(decoded_settings.page_size, 50);
    let settings_json = serde_json::to_value(&decoded_settings).unwrap();
    assert_eq!(settings_json["libraryDownloadCacheEnabled"], false);
    assert_eq!(settings_json["favoritesSort"], "added_desc");
    assert_eq!(settings_json["pageSize"], 50);

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn library_download_cache_background_download_stores_song_file() {
    let dir = temp_test_dir("library_download_bg");
    let src_file = dir.join("upstream.flac");
    let payload = vec![0x77u8; 24 * 1024];
    std::fs::write(&src_file, &payload).unwrap();

    let proxy = AudioProxy::start().await.expect("start proxy");
    let upstream_url = proxy
        .register(src_file.to_string_lossy().to_string(), HashMap::new())
        .await;

    let cache = CacheManager::new(&dir).expect("init cache");
    let mut track = sample_track();
    track.id = "bg_999".to_string();
    track.name = "稻香".to_string();
    track.artist = "周杰伦".to_string();

    let mut keys = std::collections::HashSet::new();
    keys.insert(make_track_key(&track));
    cache.set_protected_library_keys(keys);

    cache.schedule_library_audio_cache(
        track.clone(),
        "flac".to_string(),
        "flac".to_string(),
        "wy".to_string(),
        upstream_url,
        HashMap::new(),
    );

    let mut cached = None;
    for _ in 0..40 {
        if let Some(hit) = cache.lookup_library_audio(&track) {
            cached = Some(hit);
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }

    let (cached_path, entry) = cached.expect("background library download cache should succeed");
    assert_eq!(entry.file_name, "周杰伦 - 稻香.flac");
    assert_eq!(entry.size_bytes, payload.len() as u64);
    assert_eq!(std::fs::read(&cached_path).unwrap(), payload);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn downloads_are_deduped_by_track_and_legacy_duplicates_are_cleaned() {
    let dir = temp_test_dir("downloads_dedupe");
    let track = sample_track();

    let legacy = vec![
        DownloadRecord {
            id: "dl-old-1".to_string(),
            track: track.clone(),
            file_path: "C:/Music/Aria/周杰伦 _ 温岚 - 屋顶.flac".to_string(),
            size_bytes: 1024,
            quality: "flac".to_string(),
            downloaded_at: 100,
        },
        // 同一首歌换了个文件名又被下载了一次（历史版本会生成 `_<id>` 副本）
        DownloadRecord {
            id: "dl-old-2".to_string(),
            track: track.clone(),
            file_path: "C:/Music/Aria/周杰伦 _ 温岚 - 屋顶_5257138.flac".to_string(),
            size_bytes: 1024,
            quality: "flac".to_string(),
            downloaded_at: 200,
        },
    ];
    std::fs::write(
        dir.join("downloads.json"),
        serde_json::to_vec_pretty(&legacy).unwrap(),
    )
    .unwrap();

    let storage = Storage::new_in_dir(dir.clone()).expect("init storage");
    let downloads = storage.list_downloads();
    assert_eq!(downloads.len(), 1, "legacy duplicates should collapse to one row");
    assert_eq!(downloads[0].id, "dl-old-2", "newest record should win");

    // 再次下载同一首歌（即使落盘到新路径）也不应新增记录
    storage
        .record_download(DownloadRecord {
            id: "dl-new".to_string(),
            track: track.clone(),
            file_path: "C:/Music/Aria/周杰伦 _ 温岚 - 屋顶 [wy].flac".to_string(),
            size_bytes: 2048,
            quality: "flac".to_string(),
            downloaded_at: 300,
        })
        .unwrap();
    let downloads = storage.list_downloads();
    assert_eq!(downloads.len(), 1);
    assert_eq!(downloads[0].id, "dl-new");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn play_stats_accumulate_and_persist() {
    let dir = temp_test_dir("play_stats");
    let track = sample_track();

    {
        let storage = Storage::new_in_dir(dir.clone()).expect("init storage");
        storage.record_play(&track, 30_000).unwrap();
        let stat = storage.record_play(&track, 45_000).unwrap();
        assert_eq!(stat.play_count, 2);
        assert_eq!(stat.total_played_ms, 75_000);
        assert!(stat.last_played_at > 0);

        let other = Track {
            id: "100".to_string(),
            name: "稻香".to_string(),
            ..track.clone()
        };
        storage.record_play(&other, 20_000).unwrap();
        let all = storage.play_stats();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].track.name, "屋顶", "higher play count should rank first");
    }

    let reloaded = Storage::new_in_dir(dir.clone()).expect("reload storage");
    let stats = reloaded.play_stats();
    assert_eq!(stats.len(), 2);
    assert_eq!(stats[0].play_count, 2);
    assert_eq!(stats[0].total_played_ms, 75_000);

    reloaded.clear_play_stats().unwrap();
    assert!(reloaded.play_stats().is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn resilient_http_clients_filter_hop_headers_and_resolve_loopback() {
    use std::collections::HashMap;
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            if let Ok((mut sock, _)) = listener.accept().await {
                let mut buf = [0u8; 1024];
                let _ = sock.read(&mut buf).await;
                let resp = "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 11\r\nConnection: close\r\n\r\n{\"ok\":true}";
                let _ = sock.write_all(resp.as_bytes()).await;
            }
        });

        let client = crate::http_utils::build_direct_client(
            Duration::from_secs(4),
            Some(Duration::from_secs(10)),
        )
        .expect("build direct client");
        let _fresh = crate::http_utils::build_fresh_http1_client(
            Duration::from_secs(4),
            Some(Duration::from_secs(10)),
        )
        .expect("build fresh http1 client");
        let _sys = crate::http_utils::build_system_proxy_client(
            Duration::from_secs(4),
            Some(Duration::from_secs(10)),
        )
        .expect("build system proxy client");

        let mut hdrs = HashMap::new();
        hdrs.insert("Connection".to_string(), "keep-alive".to_string());
        hdrs.insert("Content-Length".to_string(), "999".to_string());
        let resp = crate::http_utils::execute_http_proxy(
            &client,
            crate::models::ProxyHttpRequest {
                url: format!("http://127.0.0.1:{port}/test"),
                method: Some("GET".to_string()),
                headers: Some(hdrs),
                body: None,
                timeout_ms: Some(5000),
            },
        )
        .await
        .expect("proxy request should succeed");
        assert_eq!(resp.status_code, 200);
        assert_eq!(resp.body, "{\"ok\":true}");
    });
}

#[test]
fn adopt_existing_library_files_rebuilds_lost_index() {
    let dir = temp_test_dir("adopt_library_cache");
    let cache = CacheManager::new(&dir).expect("init cache");
    let lib_dir = cache.library_download_dir().to_path_buf();

    let track1 = Track {
        id: "1001".to_string(),
        source: "wy".to_string(),
        name: "晴天".to_string(),
        artist: "周杰伦".to_string(),
        album: "叶惠美".to_string(),
        duration_ms: 269_000,
        cover_url: None,
        qualities: vec!["flac".to_string()],
        extra: serde_json::Value::Null,
    };
    let track2 = Track {
        id: "2002".to_string(),
        source: "tx".to_string(),
        name: "江南".to_string(),
        artist: "林俊杰".to_string(),
        album: "第二天堂".to_string(),
        duration_ms: 267_000,
        cover_url: None,
        qualities: vec!["320k".to_string()],
        extra: serde_json::Value::Null,
    };

    // Simulate pre-existing cached audio files on disk with no index.json
    std::fs::write(lib_dir.join("周杰伦 - 晴天 [wy_1001].flac"), vec![0x55u8; 8192]).unwrap();
    std::fs::write(lib_dir.join("林俊杰 - 江南.mp3"), vec![0x66u8; 8192]).unwrap();
    // Custom LX source tag — the generic "contains '_'" rule must strip it too.
    let track3 = Track {
        id: "cm_42".to_string(),
        source: "lx_demo".to_string(),
        name: "富士山下".to_string(),
        artist: "陈奕迅".to_string(),
        album: "What's Going On…?".to_string(),
        duration_ms: 253_000,
        cover_url: None,
        qualities: vec!["320k".to_string()],
        extra: serde_json::Value::Null,
    };
    std::fs::write(lib_dir.join("陈奕迅 - 富士山下 [lx_demo_cm_42].m4a"), vec![0x77u8; 8192]).unwrap();
    let _ = std::fs::remove_file(lib_dir.join("index.json"));

    let reloaded = CacheManager::new(&dir).expect("reload cache");
    assert!(!reloaded.has_library_audio(&track1));
    assert!(!reloaded.has_library_audio(&track2));
    assert!(!reloaded.has_library_audio(&track3));

    let adopted = reloaded.adopt_existing_library_files(&[
        track1.clone(),
        track2.clone(),
        track3.clone(),
    ]);
    assert_eq!(adopted, 3);
    assert!(reloaded.has_library_audio(&track1));
    assert!(reloaded.has_library_audio(&track2));
    assert!(reloaded.has_library_audio(&track3));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn relocate_to_base_moves_every_cache_folder_and_repoints_manager() {
    let dir = temp_test_dir("relocate_cache");
    let default_base = dir.join("default");
    let custom_base = dir.join("custom");

    let cache = CacheManager::new(&default_base).expect("init cache");
    std::fs::create_dir_all(cache.cache_dir().join("audio")).unwrap();
    std::fs::create_dir_all(cache.cache_dir().join("lyrics")).unwrap();
    std::fs::write(cache.cache_dir().join("audio").join("a.mp3"), vec![1u8; 8192]).unwrap();
    std::fs::write(cache.cache_dir().join("lyrics").join("a.lrc"), "lyric").unwrap();
    std::fs::write(cache.library_download_dir().join("b.flac"), vec![2u8; 8192]).unwrap();

    let (moved, failed) = cache.relocate_to_base(&custom_base).expect("relocate");
    assert_eq!(failed, 0, "no file should fail to move");
    assert!(moved >= 3, "expected at least three files moved, got {moved}");

    assert!(custom_base.join("cache").join("audio").join("a.mp3").exists());
    assert!(custom_base.join("cache").join("lyrics").join("a.lrc").exists());
    assert!(custom_base.join("library_cache").join("b.flac").exists());
    assert!(!default_base.join("cache").join("audio").join("a.mp3").exists());

    assert_eq!(cache.cache_dir(), custom_base.join("cache"));
    assert_eq!(cache.library_download_dir(), custom_base.join("library_cache"));

    // A manager created for the new root sees the same layout (files stay put).
    let reopened = CacheManager::new(&custom_base).expect("reopen cache");
    assert!(reopened.cache_dir().join("audio").join("a.mp3").exists());

    let _ = std::fs::remove_dir_all(&dir);
}
