import AppKit
import SwiftUI
import UniformTypeIdentifiers

struct SettingsView: View {
    @Environment(AriaAppState.self) private var state
    @State private var webdavStatus = ""
    @State private var cacheStats = CacheStats()

    var body: some View {
        @Bindable var bindable = state
        Form {
            Section("外观与主题") {
                Picker("主题模式", selection: Binding(
                    get: { state.settings.themeMode },
                    set: { var s = state.settings; s.themeMode = $0; state.saveSettings(s) }
                )) {
                    Text("深色").tag("dark")
                    Text("浅色").tag("light")
                    Text("跟随系统").tag("system")
                }
                Picker("强调色", selection: Binding(
                    get: { state.settings.accentColor },
                    set: { var s = state.settings; s.accentColor = $0; state.saveSettings(s) }
                )) {
                    Text("靛紫").tag("indigo")
                    Text("海蓝").tag("blue")
                    Text("品红").tag("pink")
                    Text("琥珀").tag("orange")
                    Text("翠绿").tag("green")
                    Text("青碧").tag("teal")
                    Text("紫罗兰").tag("purple")
                }
            }

            Section("音质与歌词") {
                Picker("优先音质", selection: Binding(
                    get: { state.settings.quality },
                    set: { var s = state.settings; s.quality = $0; state.saveSettings(s) }
                )) {
                    Text("标准 (128k)").tag("128k")
                    Text("高品 (320k)").tag("320k")
                    Text("无损 (FLAC)").tag("flac")
                    Text("母带 (Hi-Res)").tag("flac24bit")
                }

                Toggle("显示翻译歌词", isOn: Binding(
                    get: { state.settings.showTranslation },
                    set: { var s = state.settings; s.showTranslation = $0; state.saveSettings(s) }
                ))

                Picker("播放页封面样式", selection: Binding(
                    get: { state.settings.npCoverMode },
                    set: { var s = state.settings; s.npCoverMode = $0; state.saveSettings(s) }
                )) {
                    Text("方形封面").tag("square")
                    Text("黑胶唱片").tag("vinyl")
                }

                Slider(
                    value: Binding(
                        get: { state.settings.lyricFontSize },
                        set: { var s = state.settings; s.lyricFontSize = $0; state.saveSettings(s) }
                    ),
                    in: 18...38, step: 1
                ) {
                    Text("歌词字号 (\(Int(state.settings.lyricFontSize))pt)")
                }
            }

            Section("缓存管理") {
                HStack {
                    Text("普通音频缓存：\(cacheStats.audioCount) 首 (\(AriaFormatting.formatBytes(cacheStats.audioBytes)))")
                    Spacer()
                    Button("清空普通缓存") {
                        state.cache.clear(scope: "all")
                        refreshCacheStats()
                    }
                }
                HStack {
                    Text("曲库离线缓存：\(cacheStats.libraryDownloadCount) 首 (\(AriaFormatting.formatBytes(cacheStats.libraryDownloadBytes)))")
                    Spacer()
                    Button("清空曲库缓存") {
                        state.cache.clear(scope: "library_downloads")
                        refreshCacheStats()
                    }
                }
            }

            Section("备份与 WebDAV 云同步（坚果云兼容）") {
                TextField("WebDAV 服务器地址", text: $bindable.settings.webdavUrl)
                TextField("用户名（邮箱）", text: $bindable.settings.webdavUsername)
                SecureField("应用专用密码", text: $bindable.settings.webdavPassword)
                TextField("远程路径", text: $bindable.settings.webdavRemotePath)

                HStack {
                    Button("测试连接") { testWebDAV() }
                    Button("上传同步到云端") { uploadWebDAV() }
                    Button("从云端拉取合并") { downloadWebDAV() }
                    Spacer()
                    Button("导出 JSON 文件") { exportBackupFile() }
                    Button("导入 JSON 文件") { importBackupFile() }
                }
                if !webdavStatus.isEmpty {
                    Text(webdavStatus).font(.caption).foregroundStyle(.secondary)
                }
            }
        }
        .formStyle(.grouped)
        .onAppear { refreshCacheStats() }
    }

    private func refreshCacheStats() {
        cacheStats = state.cache.stats(settings: state.settings)
    }

    private func currentWebDAVConfig() -> WebDavConfig {
        WebDavConfig(
            url: state.settings.webdavUrl,
            username: state.settings.webdavUsername,
            password: state.settings.webdavPassword,
            remotePath: state.settings.webdavRemotePath
        )
    }

    private func testWebDAV() {
        Task {
            do {
                let res = try await state.backupService.testWebDAV(config: currentWebDAVConfig())
                webdavStatus = res.message
            } catch {
                webdavStatus = "测试失败：\(error.localizedDescription)"
            }
        }
    }

    private func uploadWebDAV() {
        Task {
            do {
                _ = try await state.backupService.uploadWebDAV(
                    storage: state.storage, config: currentWebDAVConfig(),
                    scopes: BackupScopeSelection(), includeCredentials: false
                )
                state.reloadFromStorage()
                webdavStatus = "已成功上传到 WebDAV"
            } catch {
                webdavStatus = "上传失败：\(error.localizedDescription)"
            }
        }
    }

    private func downloadWebDAV() {
        Task {
            do {
                _ = try await state.backupService.downloadWebDAV(
                    storage: state.storage, config: currentWebDAVConfig(),
                    scopes: BackupScopeSelection(), mode: .merge, preserveCredentials: true
                )
                state.reloadFromStorage()
                webdavStatus = "已从 WebDAV 合并恢复"
            } catch {
                webdavStatus = "拉取失败：\(error.localizedDescription)"
            }
        }
    }

    private func exportBackupFile() {
        let panel = NSSavePanel()
        panel.nameFieldStringValue = "aria-backup.json"
        panel.allowedContentTypes = [.json]
        if panel.runModal() == .OK, let url = panel.url,
           let json = try? state.backupService.exportJSON(storage: state.storage, scopes: BackupScopeSelection(), includeCredentials: false) {
            try? json.data(using: .utf8)?.write(to: url, options: .atomic)
            state.showToast("已导出备份文件")
        }
    }

    private func importBackupFile() {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.json]
        if panel.runModal() == .OK, let url = panel.url,
           let text = try? String(contentsOf: url, encoding: .utf8),
           let bundle = try? state.backupService.parseBundle(text) {
            try? state.backupService.applyBundle(storage: state.storage, bundle: bundle, scopes: BackupScopeSelection(), mode: .merge, preserveCredentials: true)
            state.reloadFromStorage()
            state.showToast("已恢复备份数据")
        }
    }
}
