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
}
