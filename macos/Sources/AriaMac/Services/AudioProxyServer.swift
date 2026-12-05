import Foundation
import Network

/// Loopback HTTP proxy server on 127.0.0.1 so AVPlayer can stream remote URLs with custom headers
/// (such as Referer) and local cached files seamlessly with HTTP Range support.
final class AudioProxyServer: @unchecked Sendable {
    struct Entry {
        let url: String
        let headers: [String: String]
    }

    private let queue = DispatchQueue(label: "com.aria.audioProxy", attributes: .concurrent)
    private var entries: [String: Entry] = [:]
    private var listener: NWListener?
    private(set) var port: UInt16 = 0

    func start() throws {
        let params = NWParameters.tcp
        params.allowLocalEndpointReuse = true
        let l = try NWListener(using: params, on: .any)
        let sem = DispatchSemaphore(value: 0)
        var startErr: Error?

        l.stateUpdateHandler = { [weak self] state in
            switch state {
            case .ready:
                self?.port = l.port?.rawValue ?? 0
                sem.signal()
            case .failed(let err):
                startErr = err
                sem.signal()
            default:
                break
            }
        }
        l.newConnectionHandler = { [weak self] conn in
            self?.handleConnection(conn)
        }
        l.start(queue: queue)
        sem.wait()
        if let err = startErr { throw err }
        listener = l
    }

    func stop() {
        listener?.cancel()
        listener = nil
    }

    func register(url: String, headers: [String: String] = [:]) -> String {
        let token = UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased()
        queue.async(flags: .barrier) {
            if self.entries.count > 256 {
                for k in Array(self.entries.keys.prefix(64)) {
                    self.entries.removeValue(forKey: k)
                }
            }
            self.entries[token] = Entry(url: url, headers: headers)
        }
        return "http://127.0.0.1:\(port)/stream/\(token)"
    }

    private func lookup(token: String) -> Entry? {
        queue.sync { entries[token] }
    }

    private func handleConnection(_ conn: NWConnection) {
        conn.start(queue: queue)
        conn.receive(minimumIncompleteLength: 1, maximumLength: 16384) { [weak self] data, _, _, err in
            guard let self, err == nil, let data, let reqText = String(data: data, encoding: .utf8) else {
                conn.cancel(); return
            }
            let lines = reqText.components(separatedBy: "\r\n")
            guard let first = lines.first else { conn.cancel(); return }
            let parts = first.split(separator: " ")
            guard parts.count >= 2 else { conn.cancel(); return }
            let method = String(parts[0]).uppercased()
            let path = String(parts[1]).split(separator: "?").first.map(String.init) ?? ""

            var reqHeaders: [String: String] = [:]
            for line in lines.dropFirst() {
                if let colon = line.firstIndex(of: ":") {
                    let k = String(line[..<colon]).trimmingCharacters(in: .whitespaces).lowercased()
                    let v = String(line[line.index(after: colon)...]).trimmingCharacters(in: .whitespaces)
                    reqHeaders[k] = v
                }
            }

            guard path.hasPrefix("/stream/") else {
                self.sendSimple(conn, code: 404, msg: "Not Found"); return
            }
            let token = String(path.dropFirst("/stream/".count))
            guard let entry = self.lookup(token: token) else {
                self.sendSimple(conn, code: 404, msg: "Token Not Found"); return
            }

            let isHead = (method == "HEAD")
            let range = reqHeaders["range"]

            if FileManager.default.fileExists(atPath: entry.url) {
                self.serveLocalFile(conn, path: entry.url, rangeHeader: range, isHead: isHead)
            } else {
                self.serveRemote(conn, entry: entry, rangeHeader: range, isHead: isHead)
            }
        }
    }

    private func serveLocalFile(_ conn: NWConnection, path: String, rangeHeader: String?, isHead: Bool) {
        guard let fh = FileHandle(forReadingAtPath: path),
              let attrs = try? FileManager.default.attributesOfItem(atPath: path),
              let total = attrs[.size] as? UInt64 else {
            sendSimple(conn, code: 404, msg: "File Not Found"); return
        }
        defer { try? fh.close() }

        let (start, end, isPartial) = parseRange(rangeHeader, total: total)
        let len = end >= start ? (end - start + 1) : 0
        let mime = guessMime(path: path)

        var header = isPartial ? "HTTP/1.1 206 Partial Content\r\n" : "HTTP/1.1 200 OK\r\n"
        header += "Content-Type: \(mime)\r\n"
        header += "Accept-Ranges: bytes\r\n"
        header += "Content-Length: \(len)\r\n"
        if isPartial {
            header += "Content-Range: bytes \(start)-\(end)/\(total)\r\n"
        }
        header += "Connection: close\r\n\r\n"

        var payload = Data(header.utf8)
        if !isHead && len > 0 {
            try? fh.seek(toOffset: start)
            if let body = try? fh.read(upToCount: Int(len)) {
                payload.append(body)
            }
        }
        conn.send(content: payload, completion: .contentProcessed { _ in conn.cancel() })
    }

    private func serveRemote(_ conn: NWConnection, entry: Entry, rangeHeader: String?, isHead: Bool) {
        Task {
            guard let url = URL(string: entry.url) else {
                self.sendSimple(conn, code: 400, msg: "Bad URL"); return
            }
            var req = URLRequest(url: url)
            req.httpMethod = isHead ? "HEAD" : "GET"
            req.timeoutInterval = 20
            for (k, v) in entry.headers { req.setValue(v, forHTTPHeaderField: k) }
            if req.value(forHTTPHeaderField: "User-Agent") == nil {
                req.setValue("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)", forHTTPHeaderField: "User-Agent")
            }
            if let rangeHeader { req.setValue(rangeHeader, forHTTPHeaderField: "Range") }

            do {
                let (data, response) = try await MusicHTTP.session.data(for: req)
                guard let http = response as? HTTPURLResponse else {
                    self.sendSimple(conn, code: 502, msg: "Bad Gateway"); return
                }
                let ct = http.value(forHTTPHeaderField: "Content-Type") ?? "audio/mpeg"
                var header = "HTTP/1.1 \(http.statusCode) \(HTTPURLResponse.localizedString(forStatusCode: http.statusCode))\r\n"
                header += "Content-Type: \(ct)\r\n"
                header += "Accept-Ranges: bytes\r\n"
                if let cr = http.value(forHTTPHeaderField: "Content-Range") {
                    header += "Content-Range: \(cr)\r\n"
                }
                header += "Content-Length: \(data.count)\r\n"
                header += "Connection: close\r\n\r\n"
                var payload = Data(header.utf8)
                if !isHead { payload.append(data) }
                conn.send(content: payload, completion: .contentProcessed { _ in conn.cancel() })
            } catch {
                self.sendSimple(conn, code: 502, msg: error.localizedDescription)
            }
        }
    }

    private func sendSimple(_ conn: NWConnection, code: Int, msg: String) {
        let resp = "HTTP/1.1 \(code) \(msg)\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        conn.send(content: Data(resp.utf8), completion: .contentProcessed { _ in conn.cancel() })
    }

    private func parseRange(_ header: String?, total: UInt64) -> (UInt64, UInt64, Bool) {
        guard total > 0 else { return (0, 0, false) }
        guard let header, header.hasPrefix("bytes=") else { return (0, total - 1, false) }
        let spec = String(header.dropFirst(6)).split(separator: ",").first ?? ""
        let parts = spec.split(separator: "-", omittingEmptySubsequences: false)
        guard parts.count == 2 else { return (0, total - 1, false) }
        let s = UInt64(parts[0]) ?? 0
        let e = parts[1].isEmpty ? (total - 1) : min(UInt64(parts[1]) ?? (total - 1), total - 1)
        return (min(s, total - 1), max(min(s, total - 1), e), true)
    }

    private func guessMime(path: String) -> String {
        switch (path as NSString).pathExtension.lowercased() {
        case "flac": return "audio/flac"
        case "m4a": return "audio/mp4"
        case "wav": return "audio/wav"
        case "ogg": return "audio/ogg"
        default: return "audio/mpeg"
        }
    }
}
