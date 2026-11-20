use std::collections::HashMap;
use std::path::PathBuf;

use crate::audio_proxy::AudioProxy;
use crate::local_music::parse_filename_artist_title;
use crate::models::{
    AppSettings, ChartInfo, DownloadRecord, LibraryState, LxSourceMeta, LyricData,
    PlaylistDetail, PlaylistSummary, ProxyHttpRequest, ProxyHttpResponse, SearchResult, StreamInfo,
    Track, UserPlaylist,
};
use crate::sources::MusicEngine;
use crate::storage::{parse_lx_header, Storage};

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
    let dir = std::env::temp_dir().join(format!("aira_test_{name}_{}", uuid::Uuid::new_v4()));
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
            creator: "Aira".to_string(),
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
    };
    let stream_val = serde_json::to_value(&stream).unwrap();
    assert_eq!(stream_val["proxyUrl"], "http://127.0.0.1:9999/stream/abc");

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
        body: "ok".to_string(),
        is_base64: false,
    };
    let presp_val = serde_json::to_value(&presp).unwrap();
    assert_eq!(presp_val["statusCode"], 200);
    assert_eq!(presp_val["isBase64"], false);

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

#[tokio::test]
async fn live_music_engine_search_charts_lyric_and_url() {
    let engine = MusicEngine::new().expect("create music engine");
    let proxy = AudioProxy::start().await.expect("start proxy");

    // 1. Live NetEase search
    let sr = engine
        .search("wy", "周杰伦 晴天", 1, 5)
        .await
        .expect("live NetEase search");
    assert!(!sr.tracks.is_empty(), "expected non-empty NetEase search results");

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

    // 5. Verify cross-source fallback: simulate a Kugou VIP track falling back to a playable source
    let vip_kg = Track {
        id: "1f7e7659b9fff4fb6f71562a61bbc25f".to_string(),
        source: "kg".to_string(),
        name: "发如雪".to_string(),
        artist: "周杰伦".to_string(),
        album: "十一月的萧邦".to_string(),
        duration_ms: 299000,
        cover_url: None,
        qualities: vec!["128k".to_string()],
        extra: serde_json::json!({ "hash": "1f7e7659b9fff4fb6f71562a61bbc25f" }),
    };
    let fallback_stream = engine
        .get_url(&vip_kg, "320k", &proxy)
        .await
        .expect("cross-source fallback stream");
    assert!(
        !fallback_stream.url.is_empty(),
        "expected fallback playable URL"
    );
}
