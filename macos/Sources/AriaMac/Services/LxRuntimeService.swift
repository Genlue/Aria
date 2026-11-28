import CommonCrypto
import Foundation
import JavaScriptCore
import zlib

struct LxInitResult: Sendable {
    let id: String
    let ok: Bool
    let error: String?
    let updateAlertLog: String?
    let updateAlertUrl: String?
    let platforms: [String]
}

struct LxResolvedUrl: Sendable {
    let url: String
    let quality: String
}

/// Native macOS JavaScriptCore sandbox for LX Music v2 custom source scripts (`window.lx` / `globalThis.lx`).
actor LxRuntimeService {
    private struct LoadedSource {
        let id: String
        let meta: LxSourceMeta
        let context: JSContext
        let requestHandler: JSValue
        let sources: [String: [String]]
        let updateAlertLog: String?
        let updateAlertUrl: String?
    }

    private var runtimes: [String: LoadedSource] = [:]

    func unloadAll() {
        runtimes.removeAll()
    }

    func unloadSource(id: String) {
        runtimes.removeValue(forKey: id)
    }

    func loadedIds() -> [String] {
        Array(runtimes.keys)
    }

    func supportedSources(for id: String? = nil) -> [String] {
        if let id, let rt = runtimes[id] {
            return Array(rt.sources.keys).sorted()
        }
        var set = Set<String>()
        for rt in runtimes.values {
            set.formUnion(rt.sources.keys)
        }
        return Array(set).sorted()
    }

    static func parseMeta(scriptText: String) -> LxSourceMeta {
        var meta = LxSourceMeta(id: UUID().uuidString, name: "未命名音源", createdAt: UInt64(Date().timeIntervalSince1970))
        let header: String
        if let range = scriptText.range(of: #"/\*[\s\S]*?\*/"#, options: .regularExpression) {
            header = String(scriptText[range])
        } else {
            header = String(scriptText.prefix(1500))
        }
        let fields: [(String, WritableKeyPath<LxSourceMeta, String>)] = [
            ("name", \.name),
            ("description", \.description),
            ("version", \.version),
            ("author", \.author),
            ("homepage", \.homepage),
        ]
        for (key, kp) in fields {
            let pattern = "@\(key)\\s+([^\\r\\n*]+)"
            if let regex = try? NSRegularExpression(pattern: pattern, options: .caseInsensitive),
               let match = regex.firstMatch(in: header, range: NSRange(header.startIndex..., in: header)),
               let r = Range(match.range(at: 1), in: header) {
                let val = String(header[r]).trimmingCharacters(in: .whitespacesAndNewlines)
                if !val.isEmpty { meta[keyPath: kp] = val }
            }
        }
        return meta
    }

    func loadSource(id: String, scriptText: String) async -> LxInitResult {
        runtimes.removeValue(forKey: id)
        let meta = Self.parseMeta(scriptText: scriptText)
        guard let ctx = JSContext() else {
            return LxInitResult(id: id, ok: false, error: "无法创建 JSContext", updateAlertLog: nil, updateAlertUrl: nil, platforms: [])
        }

        var lastJsError: String?
        ctx.exceptionHandler = { _, exception in
            lastJsError = exception?.toString()
        }

        installPolyfills(in: ctx)

        var requestHandler: JSValue?
        var initedContinuation: CheckedContinuation<[String: Any], Never>?
        var initedPayload: [String: Any]?
        var updateAlertLog: String?
        var updateAlertUrl: String?

        let onFn: @convention(block) (String, JSValue) -> JSValue = { eventName, handler in
            if eventName == "request" {
                requestHandler = handler
            }
            return JSValue(undefinedIn: ctx).invokeMethod("constructor", withArguments: []) ?? JSValue(undefinedIn: ctx)
        }

        let sendFn: @convention(block) (String, JSValue) -> Void = { eventName, data in
            let dict = data.toDictionary() as? [String: Any] ?? [:]
            if eventName == "inited" {
                initedPayload = dict
                if let cont = initedContinuation {
                    initedContinuation = nil
                    cont.resume(returning: dict)
                }
            } else if eventName == "updateAlert" {
                updateAlertLog = dict["log"] as? String
                updateAlertUrl = dict["updateUrl"] as? String
            }
        }

        let requestFn: @convention(block) (String, JSValue, JSValue) -> JSValue = { url, optsOrCb, maybeCb in
            let cb: JSValue
            let opts: [String: Any]
            if optsOrCb.isObject && !optsOrCb.isUndefined && optsOrCb.invokeMethod("call", withArguments: nil) == nil,
               !(String(describing: optsOrCb.toObject()).contains("Function")) {
                opts = optsOrCb.toDictionary() as? [String: Any] ?? [:]
                cb = maybeCb
            } else if optsOrCb.isInstance(of: ctx.objectForKeyedSubscript("Function")) {
                opts = [:]
                cb = optsOrCb
            } else {
                opts = optsOrCb.toDictionary() as? [String: Any] ?? [:]
                cb = maybeCb
            }
            var cancelled = false
            Task {
                do {
                    let resp = try await Self.executeHttpRequest(url: url, options: opts)
                    if !cancelled && !cb.isUndefined && !cb.isNull {
                        cb.call(withArguments: [NSNull(), resp, resp["body"] ?? NSNull()])
                    }
                } catch {
                    if !cancelled && !cb.isUndefined && !cb.isNull {
                        let jsErr = JSValue(newErrorFromMessage: error.localizedDescription, in: ctx)
                        cb.call(withArguments: [jsErr as Any, NSNull(), NSNull()])
                    }
                }
            }
            let cancelBlock: @convention(block) () -> Void = { cancelled = true }
            return JSValue(object: cancelBlock, in: ctx)
        }

        // Build lx object
        let lxInitScript = """
        (function(onFn, sendFn, reqFn, md5Fn, aesFn, randFn, zlibFn, infoObj) {
          var EVENT_NAMES = { request: 'request', inited: 'inited', updateAlert: 'updateAlert' };
          function wrapBuf(arr) {
            var u8 = arr instanceof Uint8Array ? arr : new Uint8Array(arr);
            u8.toString = function(fmt) { return globalThis.__ariaBufToString(u8, fmt || 'utf8'); };
            return u8;
          }
          globalThis.__ariaWrapBuf = wrapBuf;
          globalThis.lx = {
            EVENT_NAMES: EVENT_NAMES,
            version: '2.0.0',
            env: 'desktop',
            currentScriptInfo: infoObj,
            utils: {
              crypto: {
                md5: function(v) { return md5Fn(v); },
                aesEncrypt: function(buf, mode, key, iv) { return wrapBuf(aesFn(buf, mode || 'cbc', key, iv || null)); },
                rsaEncrypt: function() { return ''; },
                randomBytes: function(n) { return wrapBuf(randFn(n | 0)); }
              },
              buffer: {
                from: function(d, enc) { return wrapBuf(globalThis.__ariaBufFrom(d, enc || 'utf8')); },
                bufToString: function(b, fmt) { return globalThis.__ariaBufToString(b, fmt || 'utf8'); }
              },
              zlib: {
                inflate: function(b) { return Promise.resolve(wrapBuf(zlibFn(b, 'inflate'))); },
                deflate: function(b) { return Promise.resolve(wrapBuf(zlibFn(b, 'deflate'))); }
              }
            },
            on: function(ev, h) { onFn(ev, h); return Promise.resolve(); },
            send: function(ev, d) { sendFn(ev, d || {}); return Promise.resolve(); },
            request: function(url, opts, cb) {
              if (typeof opts === 'function') { return reqFn(url, {}, opts); }
              return reqFn(url, opts || {}, cb);
            }
          };
          globalThis.window = globalThis;
          globalThis.self = globalThis;
        })
        """

        let md5Block: @convention(block) (JSValue) -> String = { val in
            let bytes = Self.jsValueToBytes(val)
            var digest = [UInt8](repeating: 0, count: Int(CC_MD5_DIGEST_LENGTH))
            bytes.withUnsafeBytes { _ = CC_MD5($0.baseAddress, CC_LONG(bytes.count), &digest) }
            return digest.map { String(format: "%02x", $0) }.joined()
        }

        let aesBlock: @convention(block) (JSValue, String, JSValue, JSValue) -> [UInt8] = { bufVal, mode, keyVal, ivVal in
            let data = Self.jsValueToBytes(bufVal)
            let key = Self.jsValueToBytes(keyVal)
            let iv = (ivVal.isNull || ivVal.isUndefined) ? [UInt8](repeating: 0, count: 16) : Self.jsValueToBytes(ivVal)
            return Self.aesEncrypt(data: data, mode: mode, key: key, iv: iv)
        }

        let randBlock: @convention(block) (Int32) -> [UInt8] = { size in
            let n = max(1, Int(size))
            var out = [UInt8](repeating: 0, count: n)
            _ = SecRandomCopyBytes(kSecRandomDefault, n, &out)
            return out
        }

        let zlibBlock: @convention(block) (JSValue, String) -> [UInt8] = { bufVal, mode in
            let data = Data(Self.jsValueToBytes(bufVal))
            if mode == "inflate" {
                return Array(Self.zlibInflate(data) ?? data)
            } else {
                return Array(Self.zlibDeflate(data) ?? data)
            }
        }

        let infoDict: [String: Any] = [
            "name": meta.name,
            "description": meta.description,
            "version": meta.version,
            "author": meta.author,
            "homepage": meta.homepage,
            "rawScript": scriptText,
        ]

        if let setupFn = ctx.evaluateScript(lxInitScript) {
            setupFn.call(withArguments: [
                unsafeBitCast(onFn, to: AnyObject.self),
                unsafeBitCast(sendFn, to: AnyObject.self),
                unsafeBitCast(requestFn, to: AnyObject.self),
                unsafeBitCast(md5Block, to: AnyObject.self),
                unsafeBitCast(aesBlock, to: AnyObject.self),
                unsafeBitCast(randBlock, to: AnyObject.self),
                unsafeBitCast(zlibBlock, to: AnyObject.self),
                infoDict,
            ])
        }

        _ = ctx.evaluateScript(scriptText)
        if let err = lastJsError {
            return LxInitResult(id: id, ok: false, error: err, updateAlertLog: updateAlertLog, updateAlertUrl: updateAlertUrl, platforms: [])
        }

        let payload: [String: Any]
        if let already = initedPayload {
            payload = already
        } else {
            payload = await withTaskGroup(of: [String: Any]?.self) { group in
                group.addTask {
                    await withCheckedContinuation { cont in
                        initedContinuation = cont
                    }
                }
                group.addTask {
                    try? await Task.sleep(nanoseconds: 8_000_000_000)
                    return nil
                }
                let first = await group.next() ?? nil
                group.cancelAll()
                return first ?? [:]
            }
        }

        let rawSources = payload["sources"] as? [String: Any] ?? [:]
        var parsedSources: [String: [String]] = [:]
        for (k, v) in rawSources {
            let dict = v as? [String: Any]
            let q = (dict?["qualitys"] as? [String]) ?? (dict?["qualities"] as? [String]) ?? ["128k", "320k"]
            parsedSources[k] = q
        }

        let hasHandler = requestHandler != nil
        let ok = hasHandler && !parsedSources.isEmpty
        if ok, let handler = requestHandler {
            runtimes[id] = LoadedSource(
                id: id,
                meta: meta,
                context: ctx,
                requestHandler: handler,
                sources: parsedSources,
                updateAlertLog: updateAlertLog,
                updateAlertUrl: updateAlertUrl
            )
            return LxInitResult(id: id, ok: true, error: nil, updateAlertLog: updateAlertLog, updateAlertUrl: updateAlertUrl, platforms: Array(parsedSources.keys).sorted())
        }

        let errMsg: String
        if let log = updateAlertLog, !log.isEmpty {
            errMsg = "音源脚本提示更新：\(log)"
        } else if !hasHandler {
            errMsg = "脚本未注册 lx.on('request', ...) 处理器"
        } else {
            errMsg = "脚本未声明任何可用音乐平台或初始化超时"
        }
        return LxInitResult(id: id, ok: false, error: errMsg, updateAlertLog: updateAlertLog, updateAlertUrl: updateAlertUrl, platforms: [])
    }

    func requestMusicUrl(source: String, track: Track, quality: String, sourceId: String) async throws -> LxResolvedUrl {
        guard let rt = runtimes[sourceId] else {
            throw MusicSourceError.unavailable("自定义音源未加载: \(sourceId)")
        }

        let qLower = quality.lowercased()
        var candidates: [String]
        if qLower == "flac24bit" || qLower == "hires" {
            candidates = ["flac24bit", "hires", "flac", "320k", "192k", "128k"]
        } else if qLower == "flac" {
            candidates = ["flac", "320k", "192k", "128k"]
        } else if qLower == "128k" {
            candidates = ["128k"]
        } else {
            candidates = ["320k", "192k", "128k"]
        }
        if let declared = rt.sources[source], !declared.isEmpty {
            let filtered = candidates.filter { declared.contains($0) }
            if !filtered.isEmpty { candidates = filtered }
        } else {
            candidates.removeAll { $0 == "hires" || $0 == "192k" }
        }

        var lastError: Error = MusicSourceError.unavailable("LX source returned no URL")
        for q in candidates {
            let musicInfo = Self.buildLxMusicInfo(source: source, track: track, quality: q)
            let arg: [String: Any] = [
                "source": source,
                "action": "musicUrl",
                "info": ["type": q, "musicInfo": musicInfo],
            ]
            do {
                let url = try await invokePromiseHandler(rt.requestHandler, context: rt.context, arg: arg)
                let trimmed = url.trimmingCharacters(in: .whitespacesAndNewlines)
                if trimmed.hasPrefix("http://") || trimmed.hasPrefix("https://") {
                    return LxResolvedUrl(url: trimmed, quality: q)
                }
            } catch {
                lastError = error
            }
        }
        throw lastError
    }

    private func invokePromiseHandler(_ handler: JSValue, context: JSContext, arg: [String: Any]) async throws -> String {
        try await withCheckedThrowingContinuation { cont in
            var settled = false
            let finish: (Result<String, Error>) -> Void = { res in
                guard !settled else { return }
                settled = true
                cont.resume(with: res)
            }

            let ret = handler.call(withArguments: [arg])
            if let str = ret?.toString(), (str.hasPrefix("http://") || str.hasPrefix("https://")) {
                finish(.success(str))
                return
            }
            let onFulfilled: @convention(block) (JSValue) -> Void = { val in
                if let s = val.toString(), s.hasPrefix("http") {
                    finish(.success(s))
                } else if let dict = val.toDictionary() as? [String: Any], let u = dict["url"] as? String {
                    finish(.success(u))
                } else {
                    finish(.failure(MusicSourceError.unavailable("LX 脚本返回无效 URL")))
                }
            }
            let onRejected: @convention(block) (JSValue) -> Void = { err in
                finish(.failure(MusicSourceError.unavailable(err.toString() ?? "LX 脚本请求失败")))
            }
            ret?.invokeMethod("then", withArguments: [
                unsafeBitCast(onFulfilled, to: AnyObject.self),
                unsafeBitCast(onRejected, to: AnyObject.self),
            ])

            Task {
                try? await Task.sleep(nanoseconds: 10_000_000_000)
                finish(.failure(MusicSourceError.unavailable("LX 音源请求超时")))
            }
        }
    }

    // MARK: - JS Polyfills & Helpers

    private func installPolyfills(in ctx: JSContext) {
        let timerJS = """
        (function() {
          var nextId = 1;
          var timers = {};
          globalThis.setTimeout = function(fn, ms) {
            var id = nextId++;
            timers[id] = true;
            var args = Array.prototype.slice.call(arguments, 2);
            globalThis.__ariaScheduleTimer(id, Number(ms) || 0, function() {
              if (!timers[id]) return;
              delete timers[id];
              fn.apply(null, args);
            });
            return id;
          };
          globalThis.clearTimeout = function(id) { delete timers[id]; };
          globalThis.setInterval = function(fn, ms) {
            var id = nextId++;
            timers[id] = true;
            function tick() {
              if (!timers[id]) return;
              fn();
              if (timers[id]) globalThis.__ariaScheduleTimer(id, Math.max(10, Number(ms) || 10), tick);
            }
            globalThis.__ariaScheduleTimer(id, Math.max(10, Number(ms) || 10), tick);
            return id;
          };
          globalThis.clearInterval = function(id) { delete timers[id]; };
          globalThis.atob = function(b64) { return globalThis.__ariaAtob(String(b64 || '')); };
          globalThis.btoa = function(bin) { return globalThis.__ariaBtoa(String(bin || '')); };
          globalThis.console = { log: function(){}, info: function(){}, warn: function(){}, error: function(){} };
        })();
        """
        let scheduleTimer: @convention(block) (Int, Double, JSValue) -> Void = { _, ms, cb in
            DispatchQueue.global().asyncAfter(deadline: .now() + max(0, ms / 1000.0)) {
                cb.call(withArguments: [])
            }
        }
        let atobFn: @convention(block) (String) -> String = { b64 in
            guard let data = Data(base64Encoded: b64) else { return "" }
            return String(bytes: data, encoding: .isoLatin1) ?? ""
        }
        let btoaFn: @convention(block) (String) -> String = { bin in
            guard let data = bin.data(using: .isoLatin1) else { return "" }
            return data.base64EncodedString()
        }
        let bufFromFn: @convention(block) (JSValue, String) -> [UInt8] = { val, enc in
            if val.isString, let s = val.toString() {
                switch enc.lowercased() {
                case "hex":
                    let clean = s.filter { $0.isHexDigit }
                    var out: [UInt8] = []
                    var idx = clean.startIndex
                    while clean.distance(from: idx, to: clean.endIndex) >= 2 {
                        let next = clean.index(idx, offsetBy: 2)
                        if let b = UInt8(clean[idx..<next], radix: 16) { out.append(b) }
                        idx = next
                    }
                    return out
                case "base64":
                    return Array(Data(base64Encoded: s) ?? Data())
                case "binary", "latin1":
                    return Array(s.data(using: .isoLatin1) ?? Data())
                default:
                    return Array(s.utf8)
                }
            }
            return Self.jsValueToBytes(val)
        }
        let bufToStrFn: @convention(block) (JSValue, String) -> String = { val, fmt in
            let bytes = Self.jsValueToBytes(val)
            let data = Data(bytes)
            switch fmt.lowercased() {
            case "hex": return bytes.map { String(format: "%02x", $0) }.joined()
            case "base64": return data.base64EncodedString()
            case "binary", "latin1": return String(data: data, encoding: .isoLatin1) ?? ""
            default: return String(data: data, encoding: .utf8) ?? ""
            }
        }
        ctx.setObject(unsafeBitCast(scheduleTimer, to: AnyObject.self), forKeyedSubscript: "__ariaScheduleTimer" as NSString)
        ctx.setObject(unsafeBitCast(atobFn, to: AnyObject.self), forKeyedSubscript: "__ariaAtob" as NSString)
        ctx.setObject(unsafeBitCast(btoaFn, to: AnyObject.self), forKeyedSubscript: "__ariaBtoa" as NSString)
        ctx.setObject(unsafeBitCast(bufFromFn, to: AnyObject.self), forKeyedSubscript: "__ariaBufFrom" as NSString)
        ctx.setObject(unsafeBitCast(bufToStrFn, to: AnyObject.self), forKeyedSubscript: "__ariaBufToString" as NSString)
        _ = ctx.evaluateScript(timerJS)
    }

    private static func jsValueToBytes(_ val: JSValue) -> [UInt8] {
        if val.isString, let s = val.toString() {
            return Array(s.utf8)
        }
        if let arr = val.toArray() as? [NSNumber] {
            return arr.map { $0.uint8Value }
        }
        if let dict = val.toDictionary() as? [String: Any], !dict.isEmpty {
            let maxIdx = dict.keys.compactMap(Int.init).max() ?? -1
            if maxIdx >= 0 {
                var out = [UInt8](repeating: 0, count: maxIdx + 1)
                for (k, v) in dict {
                    if let idx = Int(k), let num = v as? NSNumber, idx < out.count {
                        out[idx] = num.uint8Value
                    }
                }
                return out
            }
        }
        return []
    }

    private static func aesEncrypt(data: [UInt8], mode: String, key: [UInt8], iv: [UInt8]) -> [UInt8] {
        let isEcb = mode.lowercased().contains("ecb")
        var keyFixed = key
        if ![16, 24, 32].contains(keyFixed.count) {
            keyFixed = Array(keyFixed.prefix(16)) + [UInt8](repeating: 0, count: max(0, 16 - keyFixed.count))
        }
        var outLength = 0
        var outBytes = [UInt8](repeating: 0, count: data.count + kCCBlockSizeAES128)
        let options = CCOptions(kCCOptionPKCS7Padding) | (isEcb ? CCOptions(kCCOptionECBMode) : 0)
        let status = CCCrypt(
            CCOperation(kCCEncrypt),
            CCAlgorithm(kCCAlgorithmAES),
            options,
            keyFixed, keyFixed.count,
            isEcb ? nil : iv,
            data, data.count,
            &outBytes, outBytes.count,
            &outLength
        )
        guard status == kCCSuccess else { return [] }
        return Array(outBytes.prefix(outLength))
    }

    private static func zlibInflate(_ data: Data) -> Data? {
        guard !data.isEmpty else { return Data() }
        var stream = z_stream()
        guard inflateInit_(&stream, ZLIB_VERSION, Int32(MemoryLayout<z_stream>.size)) == Z_OK else { return nil }
        defer { inflateEnd(&stream) }
        var out = Data()
        var buf = [UInt8](repeating: 0, count: 16384)
        let ok = data.withUnsafeBytes { raw -> Bool in
            guard let ptr = raw.bindMemory(to: Bytef.self).baseAddress else { return false }
            stream.next_in = UnsafeMutablePointer(mutating: ptr)
            stream.avail_in = uInt(data.count)
            var status: Int32 = Z_OK
            repeat {
                status = buf.withUnsafeMutableBufferPointer { outPtr in
                    stream.next_out = outPtr.baseAddress
                    stream.avail_out = 16384
                    return zlib.inflate(&stream, Z_NO_FLUSH)
                }
                let wrote = 16384 - Int(stream.avail_out)
                if wrote > 0 { out.append(buf, count: wrote) }
            } while status == Z_OK
            return status == Z_STREAM_END
        }
        return ok ? out : nil
    }

    private static func zlibDeflate(_ data: Data) -> Data? {
        guard !data.isEmpty else { return Data() }
        var stream = z_stream()
        guard deflateInit_(&stream, Z_DEFAULT_COMPRESSION, ZLIB_VERSION, Int32(MemoryLayout<z_stream>.size)) == Z_OK else { return nil }
        defer { deflateEnd(&stream) }
        var out = Data()
        var buf = [UInt8](repeating: 0, count: 16384)
        let ok = data.withUnsafeBytes { raw -> Bool in
            guard let ptr = raw.bindMemory(to: Bytef.self).baseAddress else { return false }
            stream.next_in = UnsafeMutablePointer(mutating: ptr)
            stream.avail_in = uInt(data.count)
            var status: Int32 = Z_OK
            repeat {
                status = buf.withUnsafeMutableBufferPointer { outPtr in
                    stream.next_out = outPtr.baseAddress
                    stream.avail_out = 16384
                    return zlib.deflate(&stream, Z_FINISH)
                }
                let wrote = 16384 - Int(stream.avail_out)
                if wrote > 0 { out.append(buf, count: wrote) }
            } while status == Z_OK
            return status == Z_STREAM_END
        }
        return ok ? out : nil
    }

    private static func executeHttpRequest(url: String, options: [String: Any]) async throws -> [String: Any] {
        let method = (options["method"] as? String ?? "GET").uppercased()
        var headers = (options["headers"] as? [String: String]) ?? [:]
        var bodyData: Data?
        if let form = (options["form"] as? [String: Any]) ?? (options["formData"] as? [String: Any]) {
            var comps = URLComponents()
            comps.queryItems = form.map { URLQueryItem(name: $0.key, value: String(describing: $0.value)) }
            bodyData = comps.percentEncodedQuery?.data(using: .utf8)
            headers["Content-Type"] = headers["Content-Type"] ?? "application/x-www-form-urlencoded"
        } else if let json = options["json"] as? [String: Any] {
            bodyData = try? JSONSerialization.data(withJSONObject: json)
            headers["Content-Type"] = headers["Content-Type"] ?? "application/json"
        } else if let bStr = options["body"] as? String {
            bodyData = bStr.data(using: .utf8)
        } else if let bObj = options["body"] {
            bodyData = try? JSONSerialization.data(withJSONObject: bObj)
            headers["Content-Type"] = headers["Content-Type"] ?? "application/json"
        }

        let timeoutMs = (options["timeout"] as? NSNumber)?.doubleValue ?? 15000
        let (data, http) = try await MusicHTTP.fetchData(
            url: url,
            method: method,
            headers: headers,
            body: bodyData,
            timeout: max(1, min(60, timeoutMs / 1000.0))
        )
        var respHeaders: [String: Any] = [:]
        for (k, v) in http.allHeaderFields {
            respHeaders[String(describing: k).lowercased()] = String(describing: v)
        }
        let rawText = String(data: data, encoding: .utf8) ?? ""
        var parsedBody: Any = rawText
        let trimmed = rawText.trimmingCharacters(in: .whitespacesAndNewlines)
        if trimmed.hasPrefix("{") || trimmed.hasPrefix("[") {
            if let jsonObj = try? JSONSerialization.jsonObject(with: data) {
                parsedBody = jsonObj
            }
        }
        return [
            "statusCode": http.statusCode,
            "statusMessage": HTTPURLResponse.localizedString(forStatusCode: http.statusCode),
            "headers": respHeaders,
            "raw": rawText,
            "body": parsedBody,
        ]
    }

    private static func buildLxMusicInfo(source: String, track: Track, quality: String) -> [String: Any] {
        var extra = (track.extra.toFoundation() as? [String: Any]) ?? [:]
        let hash128 = (extra["hash"] as? String ?? (source == "kg" ? track.id : "")).lowercased()
        let hash320 = (extra["320hash"] as? String ?? extra["hash320"] as? String ?? "").lowercased()
        let hashFlac = (extra["sqhash"] as? String ?? extra["hashFlac"] as? String ?? "").lowercased()
        let hashHires = (extra["highhash"] as? String ?? extra["hashHires"] as? String ?? "").lowercased()

        let qLower = quality.lowercased()
        let targetHash: String
        if qLower == "flac24bit" || qLower == "hires" { targetHash = [hashHires, hashFlac, hash320, hash128].first { !$0.isEmpty } ?? "" }
        else if qLower == "flac" { targetHash = [hashFlac, hash320, hash128].first { !$0.isEmpty } ?? "" }
        else if qLower == "320k" { targetHash = [hash320, hash128].first { !$0.isEmpty } ?? "" }
        else { targetHash = hash128 }

        let qualities = track.qualities.isEmpty ? ["128k", "320k"] : track.qualities
        var _types: [String: Any] = [:]
        var types: [[String: Any]] = []
        for q in qualities {
            let entry: [String: Any] = targetHash.isEmpty ? ["size": ""] : ["size": "", "hash": targetHash]
            _types[q] = entry
            var item = entry; item["type"] = q
            types.append(item)
        }

        let songmid = (extra["songmid"] as? String) ?? (source == "kg" ? ((extra["albumAudioId"] as? String) ?? (extra["audioId"] as? String) ?? track.id) : track.id)
        let songId = (extra["songId"] as? String) ?? track.id
        let mediaMid = (extra["mediaMid"] as? String) ?? (extra["strMediaMid"] as? String) ?? songmid
        let albumId = (extra["albumMid"] as? String) ?? (extra["albumId"] as? String) ?? ""
        let hashField = targetHash.isEmpty ? (source == "kg" ? track.id : "") : targetHash

        extra["id"] = track.id
        extra["songmid"] = songmid
        extra["songId"] = songId
        extra["strMediaMid"] = mediaMid
        extra["media_mid"] = mediaMid
        extra["albumId"] = albumId
        extra["albummid"] = albumId
        extra["name"] = track.name
        extra["singer"] = track.artist
        extra["albumName"] = track.album
        extra["img"] = track.coverUrl ?? ""
        extra["interval"] = AriaFormatting.formatDuration(track.durationMs)
        extra["duration"] = Int(track.durationMs / 1000)
        extra["source"] = source
        extra["types"] = types
        extra["_types"] = _types
        if !hashField.isEmpty { extra["hash"] = hashField }
        extra["meta"] = [
            "songId": source == "tx" ? songmid : songId,
            "rawSongId": songId,
            "albumId": albumId,
            "strMediaMid": mediaMid,
            "albumName": track.album,
            "picUrl": track.coverUrl ?? "",
            "types": types,
            "_types": _types,
        ]
        return extra
    }
}
