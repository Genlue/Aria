import XCTest
@testable import AriaMac

final class AriaMacTests: XCTestCase {
    func testLrcParserAndBilingualAlignment() {
        let lrc = "[00:12.50]Hello world\n[00:18.00]Second line"
        let trans = "[00:12.55]你好世界\n[00:18.00]第二行"
        let lines = LrcParser.parse(lrc: lrc, tlyric: trans)
        XCTAssertEqual(lines.count, 2)
        XCTAssertEqual(lines[0].text, "Hello world")
        XCTAssertEqual(lines[0].translation, "你好世界")
        XCTAssertEqual(lines[1].timeMs, 18_000)
    }

    func testKuwoSingleQuoteJsonAndBilingualLrc() throws {
        let raw = "{'TOTAL':'2','abslist':[{'MUSICRID':'MUSIC_123','SONGNAME':'Test','ARTIST':'A&B'}]}"
        let parsed = try KuwoProvider.parseKuwoJSON(raw)
        XCTAssertEqual(parsed["TOTAL"] as? String, "2")

        let entries: [(Double, String)] = [
            (1.0, "Line 1"), (1.0, "第一行"),
            (5.0, "Line 2"), (5.0, "第二行"),
            (9.0, "Line 3"), (9.0, "第三行"),
        ]
        let lyric = KuwoProvider.parseLrclist(entries)
        XCTAssertTrue(lyric.lyric.contains("Line 1"))
        XCTAssertTrue(lyric.tlyric?.contains("第一行") ?? false)
    }

    func testStrictTrackMatcherRejectsCover() {
        let orig = Track(id: "1", source: "wy", name: "晴天", artist: "周杰伦", durationMs: 269_000)
        let cover = Track(id: "2", source: "tx", name: "晴天 (原唱 周杰伦)", artist: "某翻唱", durationMs: 269_000)
        let valid = Track(id: "3", source: "tx", name: "晴天", artist: "周杰伦", durationMs: 269_500)
        XCTAssertNil(MusicEngine.matchTrackScore(target: orig, cand: cover))
        XCTAssertNotNil(MusicEngine.matchTrackScore(target: orig, cand: valid))
    }

    func testLrcOffsetAndInlineBilingualMerge() {
        let lrc = "[offset:-500]\n[00:10.00]Hello\n[00:10.00]你好"
        let lines = LrcParser.parse(lrc: lrc, tlyric: nil)
        XCTAssertEqual(lines.count, 1)
        XCTAssertEqual(lines[0].timeMs, 10_500)
        XCTAssertEqual(lines[0].text, "Hello")
        XCTAssertEqual(lines[0].translation, "你好")
    }

    func testCrossPlatformBackupPartialDecodingAndSanitization() throws {
        // Simulates a partial Windows aria-backup.json missing newer fields
        let raw = """
        {
          "format": "aria-backup",
          "version": 1,
          "settings": {
            "quality": "flac",
            "downloadDir": "C:\\\\Users\\\\Demo\\\\Music\\\\Aria",
            "localFolders": ["C:\\\\Music", "/Users/demo/Music"]
          },
          "playlists": [
            {
              "id": "pl-1",
              "name": "Win歌单",
              "tracks": [
                { "id": "100", "source": "wy", "name": "Song", "artist": "Singer" }
              ]
            }
          ],
          "favorites": [
            { "id": "200", "source": "tx", "name": "Fav", "artist": "Art" }
          ]
        }
        """
        let svc = BackupWebDAVService()
        let bundle = try svc.parseBundle(raw)
        XCTAssertEqual(bundle.settings?.quality, "flac")
        XCTAssertEqual(bundle.playlists?.first?.name, "Win歌单")
        XCTAssertEqual(bundle.favorites?.count, 1)

        let inspect = svc.inspectBundle(bundle)
        XCTAssertTrue(inspect.hasSettings)
        XCTAssertEqual(inspect.playlistsCount, 1)
        XCTAssertEqual(inspect.favoritesCount, 1)

        XCTAssertFalse(StorageService.isValidMacOSPath("C:\\Users\\Demo\\Music"))
        XCTAssertTrue(StorageService.isValidMacOSPath("/Users/demo/Music"))
        XCTAssertThrowsError(try StorageService.validateLxSourceId("../evil"))
    }

    func testUpdateServiceSemverComparison() {
        XCTAssertEqual(UpdateService.parseSemverTuple("v1.4.0")?.0, 1)
        XCTAssertEqual(UpdateService.parseSemverTuple("V1.4.2-beta.1")?.2, 2)
        XCTAssertTrue(UpdateService.isNewerVersion(current: "1.4.0", latest: "1.4.1"))
        XCTAssertTrue(UpdateService.isNewerVersion(current: "1.4.0", latest: "v2.0.0"))
        XCTAssertFalse(UpdateService.isNewerVersion(current: "1.4.0", latest: "1.4.0"))
        XCTAssertFalse(UpdateService.isNewerVersion(current: "1.5.0", latest: "1.4.9"))
    }
}
