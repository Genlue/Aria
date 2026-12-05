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

    func testUpdateServiceGitHubWebFallbackParsers() {
        let jsonStr = #"{"id":470194419,"tag_name":"v1.6.4","update_url":"/Genlue/Aria/releases/tag/v1.6.4"}"#
        let tag = UpdateService.extractTagFromWebLatest(
            data: Data(jsonStr.utf8),
            body: jsonStr,
            finalUrl: "https://github.com/Genlue/Aria/releases/tag/v1.6.4",
            repoSlug: "Genlue/Aria"
        )
        XCTAssertEqual(tag, "v1.6.4")

        XCTAssertTrue(
            UpdateService.isNoReleasesWebResponse(
                body: #"{"payload":{"releasesIndexRoute":{}}}"#,
                finalUrl: "https://github.com/octocat/Hello-World/releases"
            )
        )
        XCTAssertFalse(
            UpdateService.isNoReleasesWebResponse(
                body: jsonStr,
                finalUrl: "https://github.com/Genlue/Aria/releases/tag/v1.6.4"
            )
        )

        let assetsHtml = """
        <ul>
          <li class="Box-row">
            <a href="/Genlue/Aria/releases/download/v1.6.4/Aria-1.6.4-android.apk"><span>Aria-1.6.4-android.apk</span></a>
            <span>sha256:07e447c4c4ca90f5</span>
            <span>22.2 MB</span>
          </li>
          <li class="Box-row">
            <a href="/Genlue/Aria/releases/download/v1.6.4/Aria-1.6.4-macOS.dmg"><span>Aria-1.6.4-macOS.dmg</span></a>
            <span>3.08 MB</span>
          </li>
        </ul>
        """
        let assets = UpdateService.parseExpandedAssetsHtml(html: assetsHtml, repoSlug: "Genlue/Aria")
        XCTAssertEqual(assets.count, 2)
        let bestMac = UpdateService.selectBestMacOSAsset(from: assets)
        XCTAssertEqual(bestMac?.name, "Aria-1.6.4-macOS.dmg")
        XCTAssertEqual(bestMac?.downloadUrl, "https://github.com/Genlue/Aria/releases/download/v1.6.4/Aria-1.6.4-macOS.dmg")
        XCTAssertTrue((bestMac?.size ?? 0) > 3_000_000)

        let atomXml = """
        <feed xmlns="http://www.w3.org/2005/Atom">
          <entry>
            <updated>2026-12-05T09:56:35Z</updated>
            <link rel="alternate" type="text/html" href="https://github.com/Genlue/Aria/releases/tag/v1.6.4"/>
            <title>Aria v1.6.4</title>
            <content type="html">&lt;p&gt;Fix updater &amp;amp; layout&lt;/p&gt;</content>
          </entry>
        </feed>
        """
        let entries = UpdateService.parseReleasesAtom(xml: atomXml, repoSlug: "Genlue/Aria")
        XCTAssertEqual(entries.count, 1)
        XCTAssertEqual(entries[0].tagName, "v1.6.4")
        XCTAssertEqual(entries[0].title, "Aria v1.6.4")
        XCTAssertEqual(entries[0].notes, "Fix updater & layout")
        XCTAssertEqual(entries[0].publishedAt, "2026-12-05T09:56:35Z")
    }

    func testAccentColorNormalizationAcrossHexAndKeys() throws {
        XCTAssertEqual(AriaAppInfo.normalizeAccentKey("#ff2d55"), "pink")
        XCTAssertEqual(AriaAppInfo.normalizeAccentKey(" #FF2D55 "), "pink")
        XCTAssertEqual(AriaAppInfo.normalizeAccentKey("rose"), "pink")
        XCTAssertEqual(AriaAppInfo.normalizeAccentKey("pink"), "pink")
        XCTAssertEqual(AriaAppInfo.accentLabel("#ff2d55"), "品红")

        let json = "{\"accentColor\":\"#ff2d55\",\"themeMode\":\"dark\"}"
        let decoded = try JSONDecoder().decode(AppSettings.self, from: Data(json.utf8))
        XCTAssertEqual(decoded.accentColor, "pink")
    }
}
