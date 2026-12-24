import AppKit
import GlassDesign
import SwiftUI
import UniformTypeIdentifiers

struct SettingsView: View {
    @Environment(AriaAppState.self) private var state

    // Cache UI
    @State private var cacheStats = CacheStats()
    @State private var showingCacheManager = false

    // WebDAV drafts & sync state
    @State private var webdavUrl = ""
    @State private var webdavUsername = ""
    @State private var webdavPassword = ""
    @State private var webdavRemotePath = ""
    @State private var webdavDraftsLoaded = false
    @State private var webdavSaveTask: Task<Void, Never>? = nil

    @State private var backupScopes = BackupScopeSelection()
    @State private var importMode: BackupImportMode = .merge
    @State private var includeCredentialsInBackup = false
    @State private var preserveLocalCredentials = true

    @State private var webdavStatus = ""
    @State private var webdavStatusIsError = false
    @State private var isWebDAVBusy = false
    @State private var webdavBusyMessage = ""
    @State private var inspectedBackup: BackupInspectResult? = nil
    @State private var selectedCategory: SettingsCategory = .generalAndAudio
    @State private var settingsSearchQuery = ""
    @State private var scrollTargetSectionId: String? = nil
    @State private var showingEqualizer = false
    @State private var pendingConfirmation: SettingsConfirmation? = nil
    @State private var restoreFromLocalFile = false

    private struct SettingsSearchEntry: Identifiable {
        let id: String
        let category: SettingsCategory
        let sectionId: String
        let title: String
        let keywords: String
    }

    private static let searchEntries: [SettingsSearchEntry] = [
        .init(id: "quality", category: .generalAndAudio, sectionId: "audio", title: "优先音质", keywords: "128k 320k flac 无损 母带 Hi-Res 音质"),
        .init(id: "defaultSource", category: .generalAndAudio, sectionId: "audio", title: "默认平台", keywords: "搜索 平台 音源 网易云 QQ 酷狗 酷我"),
        .init(id: "pageSize", category: .generalAndAudio, sectionId: "audio", title: "列表每页数量", keywords: "分页 数量 20 50 100 200"),
        .init(id: "eq", category: .generalAndAudio, sectionId: "audio", title: "均衡器", keywords: "EQ 调音 音效 频段"),
        .init(id: "menuBarIcon", category: .generalAndAudio, sectionId: "menubar", title: "菜单栏快捷图标", keywords: "菜单栏 状态栏 图标 开关 调节 前景"),
        .init(id: "menuBarStyle", category: .generalAndAudio, sectionId: "menubar", title: "菜单栏图标样式与曲名显示", keywords: "菜单栏 模板 原色 曲名 标题"),
        .init(id: "downloadDir", category: .generalAndAudio, sectionId: "download", title: "下载目录", keywords: "下载 路径 文件夹 保存"),
        .init(id: "cachePolicy", category: .cacheAndStorage, sectionId: "cache", title: "缓存开关与容量上限", keywords: "缓存 自动 预缓存 收藏 歌单 离线 上限"),
        .init(id: "cacheManage", category: .cacheAndStorage, sectionId: "cache", title: "已缓存歌曲管理与清理", keywords: "清理 缓存 同步 音频 歌词"),
        .init(id: "cacheDir", category: .cacheAndStorage, sectionId: "cacheDir", title: "缓存目录位置", keywords: "缓存 目录 迁移 文件夹"),
        .init(id: "theme", category: .appearanceAndLyrics, sectionId: "appearance", title: "主题模式与强调色", keywords: "深色 浅色 跟随系统 强调色 主题 外观"),
        .init(id: "npCover", category: .appearanceAndLyrics, sectionId: "appearance", title: "播放页封面与流体背景", keywords: "沉浸 播放页 方形 黑胶 流体 极光 旋涡 律动 棱镜 动效"),
        .init(id: "lyrics", category: .appearanceAndLyrics, sectionId: "lyrics", title: "歌词排版与景深", keywords: "歌词 字号 行间距 放大 压暗 柔焦 翻译 对齐"),
        .init(id: "webdav", category: .backupAndCloudSync, sectionId: "webdav", title: "WebDAV 云同步", keywords: "WebDAV 坚果云 同步 云备份 服务器 密码"),
        .init(id: "backup", category: .backupAndCloudSync, sectionId: "webdav", title: "本地 JSON 备份与恢复", keywords: "导入 导出 备份 恢复 合并 覆盖"),
        .init(id: "updater", category: .shortcutsAndAbout, sectionId: "about", title: "软件更新与关于", keywords: "更新 检查 版本 自动更新 DMG GitHub"),
        .init(id: "shortcuts", category: .shortcutsAndAbout, sectionId: "shortcuts", title: "快捷键参考", keywords: "快捷键 空格 暂停 音量 播放页"),
    ]

    private var filteredSearchEntries: [SettingsSearchEntry] {
        let q = settingsSearchQuery.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard !q.isEmpty else { return [] }
        return Self.searchEntries.filter { entry in
            entry.title.lowercased().contains(q)
                || entry.category.title.lowercased().contains(q)
                || entry.keywords.lowercased().contains(q)
        }
    }

    private enum SettingsCategory: String, CaseIterable, Identifiable {
        case generalAndAudio
        case cacheAndStorage
        case appearanceAndLyrics
        case backupAndCloudSync
        case shortcutsAndAbout

        var id: String { rawValue }

        var title: String {
            switch self {
            case .generalAndAudio: return "常规与音频"
            case .cacheAndStorage: return "缓存与存储"
            case .appearanceAndLyrics: return "外观与歌词"
            case .backupAndCloudSync: return "备份与云同步"
            case .shortcutsAndAbout: return "快捷键与关于"
            }
        }

        var systemImage: String {
            switch self {
            case .generalAndAudio: return "slider.horizontal.3"
            case .cacheAndStorage: return "internaldrive"
            case .appearanceAndLyrics: return "paintpalette"
            case .backupAndCloudSync: return "cloud"
            case .shortcutsAndAbout: return "keyboard"
            }
        }
    }

    private enum SettingsConfirmation: String, Identifiable {
        case clearAudioCache
        case clearLyricCache
        case clearLibraryCache
        case replaceRestore

        var id: String { rawValue }

        var title: String {
            switch self {
            case .clearAudioCache: return "清空普通缓存？"
            case .clearLyricCache: return "清空歌词缓存？"
            case .clearLibraryCache: return "清空曲库离线缓存？"
            case .replaceRestore: return "覆盖恢复备份？"
            }
        }

        var message: String {
            switch self {
            case .clearAudioCache: return "普通音频缓存将被删除，下次播放时会重新下载。"
            case .clearLyricCache: return "已缓存的歌词将被删除，下次播放时会重新获取。"
            case .clearLibraryCache: return "曲库离线缓存将被删除，收藏与歌单本身不会受影响。"
            case .replaceRestore: return "完全覆盖模式会替换所选范围内的本地数据，此操作不可撤销。建议先导出备份。"
            }
        }
    }

    private var webdavDraftSignature: String {
        "\(webdavUrl)\u{0}\(webdavUsername)\u{0}\(webdavPassword)\u{0}\(webdavRemotePath)"
    }

    var body: some View {
        HStack(spacing: 0) {
            categorySidebar
                .frame(width: 216)
                .frame(maxHeight: .infinity, alignment: .top)

            Divider()

            ScrollViewReader { scrollProxy in
                categoryForm
                    .formStyle(.grouped)
                    .frame(maxWidth: 760)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
                    .onChange(of: scrollTargetSectionId) { _, target in
                        guard let target else { return }
                        withAnimation(.easeInOut(duration: 0.22)) {
                            scrollProxy.scrollTo(target, anchor: .top)
                        }
                        scrollTargetSectionId = nil
                    }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .onAppear {
            refreshCacheStats()
            syncWebDAVDraftsFromState()
        }
        .onDisappear {
            webdavSaveTask?.cancel()
            if webdavDraftsLoaded {
                persistWebDAVDrafts(silent: true)
            }
        }
        .onChange(of: webdavDraftSignature) { _, _ in
            guard webdavDraftsLoaded else { return }
            scheduleDebouncedWebDAVSave()
        }
        .onChange(of: state.isSyncingLibraryCache) { _, isSyncing in
            if !isSyncing {
                refreshCacheStats()
            }
        }
        .sheet(isPresented: $showingCacheManager) {
            CacheEntriesSheet {
                refreshCacheStats()
            }
            .environment(state)
            .tint(state.accentSwiftColor)
            .accentColor(state.accentSwiftColor)
        }
        .sheet(isPresented: $showingEqualizer) {
            EqPopoverView()
                .environment(state)
                .tint(state.accentSwiftColor)
                .accentColor(state.accentSwiftColor)
                .frame(minWidth: 360, minHeight: 280)
        }
        .confirmationDialog(
            Text(pendingConfirmation?.title ?? ""),
            isPresented: Binding(
                get: { pendingConfirmation != nil },
                set: { if !$0 { pendingConfirmation = nil } }
            ),
            titleVisibility: .visible
        ) {
            Button("确认", role: .destructive) {
                performConfirmedAction(pendingConfirmation)
                pendingConfirmation = nil
            }
            Button("取消", role: .cancel) { pendingConfirmation = nil }
        } message: {
            Text(pendingConfirmation?.message ?? "")
        }
    }

    private var categorySidebar: some View {
        VStack(spacing: 0) {
            HStack(spacing: 4) {
                TextField("搜索设置项", text: $settingsSearchQuery)
                    .textFieldStyle(.roundedBorder)
                    .overlay(alignment: .trailing) {
                        if !settingsSearchQuery.isEmpty {
                            Button {
                                settingsSearchQuery = ""
                            } label: {
                                Image(systemName: "xmark.circle.fill")
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                            }
                            .buttonStyle(.plain)
                            .padding(.trailing, 6)
                            .help("清除搜索")
                        }
                    }
            }
            .padding(.horizontal, 12)
            .padding(.top, 12)
            .padding(.bottom, 6)

            if settingsSearchQuery.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                List {
                    Section("设置") {
                        ForEach(SettingsCategory.allCases) { category in
                            let isSelected = selectedCategory == category
                            Button {
                                selectedCategory = category
                            } label: {
                                Label {
                                    Text(category.title)
                                        .fontWeight(isSelected ? .semibold : .regular)
                                        .foregroundStyle(isSelected ? state.accentSwiftColor : .primary)
                                } icon: {
                                    Image(systemName: category.systemImage)
                                        .foregroundStyle(state.accentSwiftColor)
                                }
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .padding(.horizontal, 4)
                                .padding(.vertical, 4)
                                .contentShape(Rectangle())
                            }
                            .buttonStyle(.plain)
                            .listRowBackground(
                                RoundedRectangle(cornerRadius: 8, style: .continuous)
                                    .fill(isSelected ? state.accentSwiftColor.opacity(0.16) : Color.clear)
                                    .padding(.horizontal, 10)
                                    .padding(.vertical, 1)
                            )
                        }
                    }
                }
                .listStyle(.sidebar)
                .scrollContentBackground(.hidden)
                .tint(state.accentSwiftColor)
                .accentColor(state.accentSwiftColor)
            } else {
                List {
                    Section("搜索结果 (\(filteredSearchEntries.count))") {
                        if filteredSearchEntries.isEmpty {
                            Text("未找到匹配设置项")
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        } else {
                            ForEach(filteredSearchEntries) { item in
                                let isSelected = selectedCategory == item.category
                                Button {
                                    let targetSection = item.sectionId
                                    selectedCategory = item.category
                                    Task { @MainActor in
                                        try? await Task.sleep(for: .milliseconds(30))
                                        scrollTargetSectionId = targetSection
                                    }
                                } label: {
                                    VStack(alignment: .leading, spacing: 2) {
                                        Text(item.title)
                                            .font(.subheadline.weight(isSelected ? .semibold : .regular))
                                            .foregroundStyle(isSelected ? state.accentSwiftColor : .primary)
                                        Text(item.category.title)
                                            .font(.caption2)
                                            .foregroundStyle(isSelected ? state.accentSwiftColor.opacity(0.85) : .secondary)
                                    }
                                    .frame(maxWidth: .infinity, alignment: .leading)
                                    .padding(.horizontal, 4)
                                    .padding(.vertical, 3)
                                    .contentShape(Rectangle())
                                }
                                .buttonStyle(.plain)
                                .listRowBackground(
                                    RoundedRectangle(cornerRadius: 8, style: .continuous)
                                        .fill(isSelected ? state.accentSwiftColor.opacity(0.16) : Color.clear)
                                        .padding(.horizontal, 10)
                                        .padding(.vertical, 1)
                                )
                            }
                        }
                    }
                }
                .listStyle(.sidebar)
                .scrollContentBackground(.hidden)
                .tint(state.accentSwiftColor)
                .accentColor(state.accentSwiftColor)
            }
        }
    }

    @ViewBuilder
    private var categoryForm: some View {
        switch selectedCategory {
        case .generalAndAudio:
            generalAndAudioSection
        case .cacheAndStorage:
            cacheAndStorageSection
        case .appearanceAndLyrics:
            appearanceAndLyricsSection
        case .backupAndCloudSync:
            backupAndWebDAVSection
        case .shortcutsAndAbout:
            shortcutsAndAboutForm
        }
    }

    // MARK: - 常规与音频

    private var generalAndAudioSection: some View {
        GlassScreen(
            heading: "常规与音频",
            description: "默认播放音质、搜索平台、均衡器、菜单栏图标与下载目录"
        ) {
            GlassSettingsGroup(title: "音频与搜索") {
                Picker("优先音质", selection: settingBinding(\.quality)) {
                    Text("标准 (128k)").tag("128k")
                    Text("高品 (320k)").tag("320k")
                    Text("无损 (FLAC)").tag("flac")
                    Text("母带 (Hi-Res)").tag("flac24bit")
                }

                Picker("默认平台", selection: settingBinding(\.defaultSource)) {
                    Text("全平台").tag("all")
                    Text("网易云").tag("wy")
                    Text("QQ音乐").tag("tx")
                    Text("酷狗").tag("kg")
                    Text("酷我").tag("kw")
                }

                Picker("列表每页数量", selection: settingBinding(\.pageSize)) {
                    Text("20 首").tag(UInt32(20))
                    Text("50 首").tag(UInt32(50))
                    Text("100 首").tag(UInt32(100))
                    Text("200 首").tag(UInt32(200))
                }
                Text("用于搜索结果及支持分页的列表")
                    .font(GlassTypography.caption)
                    .foregroundStyle(.secondary)

                Button {
                    showingEqualizer = true
                } label: {
                    HStack {
                        Label("均衡器", systemImage: "slider.horizontal.3")
                        Spacer()
                        Text(state.eqPreset == "flat" ? "默认" : state.eqPreset)
                            .font(GlassTypography.caption)
                            .foregroundStyle(.secondary)
                        Image(systemName: "chevron.right")
                            .font(.caption2)
                            .foregroundStyle(.tertiary)
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
            }
            .id("audio")

            GlassSettingsGroup(title: "菜单栏快捷图标") {
                Toggle("在菜单栏显示快捷图标", isOn: settingBinding(\.showMenuBarIcon))

                if state.settings.showMenuBarIcon {
                    Picker("图标样式", selection: settingBinding(\.menuBarIconStyle)) {
                        Text("自适应菜单栏（推荐）").tag("auto")
                        Text("软件图标原色前景").tag("brand")
                    }

                    Toggle("在菜单栏显示当前曲目名称", isOn: settingBinding(\.menuBarShowTitle))
                }
            }
            .id("menubar")

            GlassSettingsGroup(title: "下载") {
                HStack(spacing: GlassSpacing.s3) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text("下载目录")
                            .font(GlassTypography.bodyMedium)
                        Text(state.settings.downloadDir)
                            .font(GlassTypography.caption)
                            .foregroundStyle(.secondary)
                            .lineLimit(1)
                            .truncationMode(.middle)
                            .textSelection(.enabled)
                    }
                    Spacer()
                    Button("选择下载目录") {
                        pickDownloadDirectory()
                    }
                    .glassButtonStyle()
                    Button("打开目录") {
                        openDownloadDirectory()
                    }
                    .glassButtonStyle()
                }
            }
            .id("download")
        }
    }

    // MARK: - 外观与歌词

    private var appearanceAndLyricsSection: some View {
        GlassScreen(
            heading: "外观与歌词",
            description: "主题模式、强调色、沉浸播放背景与歌词排版"
        ) {
            GlassSettingsGroup(title: "外观") {
                Picker("主题模式", selection: settingBinding(\.themeMode)) {
                    Text("深色").tag("dark")
                    Text("浅色").tag("light")
                    Text("跟随系统").tag("system")
                }

                Picker("强调色", selection: accentColorBinding) {
                    ForEach(AriaAppInfo.accentPresets, id: \.key) { preset in
                        Text(preset.label).tag(preset.key)
                    }
                }

                Picker("播放页封面样式", selection: settingBinding(\.npCoverMode)) {
                    Text("方形封面").tag("square")
                    Text("黑胶唱片").tag("vinyl")
                }

                Toggle("播放页流体背景", isOn: settingBinding(\.npBgFlow))

                Picker("背景动效", selection: settingBinding(\.npBgEffect)) {
                    Text("流体").tag("fluid")
                    Text("极光").tag("aurora")
                    Text("旋涡").tag("vortex")
                    Text("律动").tag("pulse")
                    Text("棱镜").tag("prism")
                }
                .onChange(of: state.settings.npBgEffect) { _, _ in
                    if !state.settings.npBgFlow {
                        settingBinding(\.npBgFlow).wrappedValue = true
                    }
                }

                Slider(value: settingBinding(\.npBgIntensity), in: 0.2...1.8, step: 0.05) {
                    Text("背景动效强度 (\(String(format: "%.2f", state.settings.npBgIntensity)))")
                }

                Slider(value: settingBinding(\.npBgSpeed), in: 0.4...2.5, step: 0.05) {
                    Text("背景流动速度 (\(String(format: "%.2f", state.settings.npBgSpeed))×)")
                }
            }
            .id("appearance")

            GlassSettingsGroup(title: "歌词排版与景深") {
                Picker("歌词对齐方式", selection: Binding(
                    get: { state.settings.lyricAlign == "center" ? "center" : "left" },
                    set: { settingBinding(\.lyricAlign).wrappedValue = $0 }
                )) {
                    Text("居左对齐").tag("left")
                    Text("居中对齐").tag("center")
                }

                Slider(value: settingBinding(\.lyricFontSize), in: 16...40, step: 1) {
                    Text("歌词字号 (\(Int(state.settings.lyricFontSize)) pt)")
                }
                Slider(value: settingBinding(\.lyricLineGap), in: 8...44, step: 1) {
                    Text("歌词行间距 (\(Int(state.settings.lyricLineGap)) pt)")
                }
                Slider(value: settingBinding(\.lyricActiveScale), in: 1.0...1.36, step: 0.02) {
                    Text("当前行放大 (\(String(format: "%.2f", state.settings.lyricActiveScale))×)")
                }
                Slider(value: settingBinding(\.lyricDimStrength), in: 0...1.5, step: 0.05) {
                    Text("非当前行压暗 (\(String(format: "%.2f", state.settings.lyricDimStrength)))")
                }
                Slider(value: settingBinding(\.lyricBlurStrength), in: 0...1.5, step: 0.05) {
                    Text("远景柔焦 (\(String(format: "%.2f", state.settings.lyricBlurStrength)))")
                }
                Slider(value: settingBinding(\.lyricAnchorOffset), in: -0.20...0.30, step: 0.02) {
                    Text("当前行高度 (\(String(format: "%+.0f%%", state.settings.lyricAnchorOffset * 100)))")
                }

                Toggle("显示翻译歌词", isOn: settingBinding(\.showTranslation))

                Button("恢复默认歌词外观") {
                    restoreDefaultLyricAppearance()
                }
                .glassButtonStyle()
            }
            .id("lyrics")
        }
    }

    // MARK: - 软件更新与关于

    private var updaterSection: some View {
        GlassSettingsGroup(title: "软件更新与关于") {
            HStack(spacing: 12) {
                AriaBrandMarkView(size: 40)
                VStack(alignment: .leading, spacing: 4) {
                    Text("Aria macOS v\(AriaAppInfo.currentVersion)")
                        .font(.headline)
                    if let repoUrl = URL(string: AriaAppInfo.repoUrl) {
                        Link("GitHub 仓库：\(AriaAppInfo.repoSlug)", destination: repoUrl)
                            .font(.caption)
                    }
                }
                Spacer()
                if state.isCheckingUpdate {
                    ProgressView()
                        .controlSize(.small)
                }
                Button("检查更新") {
                    Task { await state.checkForUpdates(silent: false) }
                }
                .glassButtonStyle(prominent: true)
                .disabled(state.isCheckingUpdate || state.isDownloadingUpdate)
            }

            if let err = state.updateErrorMessage, !err.isEmpty {
                Label(err, systemImage: "exclamationmark.triangle.fill")
                    .font(.caption)
                    .foregroundStyle(.orange)
                    .textSelection(.enabled)
            }

            if let info = state.updateInfo {
                VStack(alignment: .leading, spacing: 10) {
                    HStack(spacing: 8) {
                        Image(systemName: info.hasUpdate ? "arrow.down.circle.fill" : "checkmark.seal.fill")
                            .foregroundStyle(info.hasUpdate ? state.accentSwiftColor : .green)
                        Text(info.hasUpdate ? "发现新版本 v\(info.latestVersion)" : "已是最新版本 (v\(info.latestVersion))")
                            .font(.subheadline.weight(.medium))
                        if !info.publishedAt.isEmpty {
                            Text("· \(String(info.publishedAt.prefix(10)))")
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                        Spacer()
                    }

                    if state.isDownloadingUpdate {
                        VStack(alignment: .leading, spacing: 4) {
                            ProgressView(value: state.updateDownloadProgress, total: 1.0)
                            let status = state.updateStatusText.isEmpty
                                ? "正在下载安装包… \(Int(state.updateDownloadProgress * 100))%"
                                : (state.updateDownloadProgress < 1.0
                                    ? "正在下载安装包… \(Int(state.updateDownloadProgress * 100))%"
                                    : state.updateStatusText)
                            Text(status)
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                    }

                    HStack(spacing: 10) {
                        if info.hasUpdate {
                            Button {
                                state.downloadAndOpenUpdate()
                            } label: {
                                Label(
                                    UpdateService.canSelfInstallRunningBundle ? "下载并自动更新" : "下载并打开更新包 (.dmg)",
                                    systemImage: UpdateService.canSelfInstallRunningBundle ? "arrow.triangle.2.circlepath.circle" : "arrow.down.doc"
                                )
                            }
                            .glassButtonStyle(prominent: true)
                            .disabled(state.isDownloadingUpdate)
                        }

                        if let releaseUrl = validHttpUrl(info.htmlUrl) {
                            Link("前往 Release 页面", destination: releaseUrl)
                                .font(.callout)
                        }
                    }

                    if info.hasUpdate {
                        Text(
                            UpdateService.canSelfInstallRunningBundle
                                ? "将自动下载、静默挂载并替换当前应用、推出虚拟磁盘后自动重启，无需手动拖入。"
                                : "打开 .dmg 安装包时会自动退出当前 Aria，拖入「Applications / 应用程序」即可无冲突覆盖升级。"
                        )
                        .font(.caption2)
                        .foregroundStyle(.secondary)
                    }

                    if !info.releaseNotes.isEmpty {
                        DisclosureGroup("更新说明 (\(info.releaseName.isEmpty ? "v\(info.latestVersion)" : info.releaseName))") {
                            Text(info.releaseNotes)
                                .font(.caption)
                                .foregroundStyle(.secondary)
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .textSelection(.enabled)
                                .padding(.top, 4)
                        }
                    }
                }
                .padding(.vertical, 4)
            }
        }
        .id("about")
    }

    // MARK: - 缓存与存储

    private var cacheAndStorageSection: some View {
        GlassScreen(heading: "缓存与存储", description: "音频/歌词缓存策略、存储占用与清理") {
        GlassSettingsGroup(title: "缓存") {
            Toggle("启用音频与歌词缓存", isOn: settingBinding(\.cacheEnabled))
            Toggle("曲库歌曲自动离线缓存", isOn: settingBinding(\.libraryDownloadCacheEnabled))
            Toggle("清理缓存时保护收藏与歌单歌曲", isOn: settingBinding(\.protectFavoriteCache))
            Toggle("预加载下一首歌曲", isOn: settingBinding(\.prefetchNext))

            Picker("缓存容量上限", selection: settingBinding(\.cacheMaxMb)) {
                Text("256 MB").tag(UInt64(256))
                Text("512 MB").tag(UInt64(512))
                Text("1 GB").tag(UInt64(1024))
                Text("2 GB").tag(UInt64(2048))
                Text("4 GB").tag(UInt64(4096))
                Text("无限制").tag(UInt64(0))
            }

            VStack(alignment: .leading, spacing: 8) {
                HStack {
                    Text("普通缓存占用")
                        .font(.subheadline.weight(.medium))
                    Spacer()
                    if cacheStats.maxBytes > 0 {
                        Text("\(AriaFormatting.formatBytes(cacheStats.totalBytes)) / \(AriaFormatting.formatBytes(cacheStats.maxBytes))")
                            .font(.caption.monospacedDigit())
                            .foregroundStyle(.secondary)
                    } else {
                        Text("\(AriaFormatting.formatBytes(cacheStats.totalBytes)) / 无限制")
                            .font(.caption.monospacedDigit())
                            .foregroundStyle(.secondary)
                    }
                }

                if cacheStats.maxBytes > 0 {
                    ProgressView(
                        value: min(Double(cacheStats.totalBytes), Double(cacheStats.maxBytes)),
                        total: Double(cacheStats.maxBytes)
                    )
                }

                Text("普通音频：\(cacheStats.audioCount) 首 (\(AriaFormatting.formatBytes(cacheStats.audioBytes))) · 歌词：\(cacheStats.lyricCount) 份 (\(AriaFormatting.formatBytes(cacheStats.lyricBytes))) · 曲库离线：\(cacheStats.libraryDownloadCount) 首 (\(AriaFormatting.formatBytes(cacheStats.libraryDownloadBytes)))")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            .padding(.vertical, 2)

            ViewThatFits(in: .horizontal) {
                HStack(spacing: 8) {
                    cacheActionButtons
                }
                VStack(alignment: .leading, spacing: 8) {
                    cacheActionButtons
                }
            }

            ViewThatFits(in: .horizontal) {
                HStack(spacing: 8) {
                    cacheClearButtons
                }
                VStack(alignment: .leading, spacing: 8) {
                    cacheClearButtons
                }
            }

            HStack(spacing: 10) {
                VStack(alignment: .leading, spacing: 2) {
                    Text("缓存位置")
                        .font(.subheadline)
                    Text(state.cache.cacheDir.path)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                        .truncationMode(.middle)
                        .textSelection(.enabled)
                }
                Spacer()
                Button("更改…") {
                    chooseCacheLocation()
                }
                .glassButtonStyle()
                .disabled(state.isSyncingLibraryCache)

                if !state.settings.cacheDir.isEmpty {
                    Button("恢复默认") {
                        applyCacheLocation(nil)
                    }
                    .glassButtonStyle()
                    .disabled(state.isSyncingLibraryCache)
                }
            }
            .id("cacheDir")
        }
        .id("cache")
        }
    }

    @ViewBuilder
    private var cacheActionButtons: some View {
        Button {
            state.syncLibraryCache()
        } label: {
            if state.isSyncingLibraryCache {
                HStack(spacing: 6) {
                    ProgressView().controlSize(.small)
                    Text("同步曲库缓存中…")
                }
            } else {
                Text("同步曲库离线缓存")
            }
        }
        .glassButtonStyle(prominent: true)
        .disabled(state.isSyncingLibraryCache)

        Button("管理缓存条目") {
            showingCacheManager = true
        }
        .glassButtonStyle()

        Button("在 Finder 中打开") {
            NSWorkspace.shared.open(state.cache.cacheDir)
        }
        .glassButtonStyle()
    }

    @ViewBuilder
    private var cacheClearButtons: some View {
        Button("清空普通缓存") {
            pendingConfirmation = .clearAudioCache
        }
        .glassButtonStyle()

        Button("清空歌词缓存") {
            pendingConfirmation = .clearLyricCache
        }
        .glassButtonStyle()

        Button("清空曲库缓存") {
            pendingConfirmation = .clearLibraryCache
        }
        .glassButtonStyle()
    }

    // MARK: - 备份与云同步

    private var backupAndWebDAVSection: some View {
        GlassScreen(heading: "备份与云同步", description: "本地 JSON 备份与 WebDAV（坚果云兼容）云同步") {
        GlassSettingsGroup(title: "WebDAV 云同步（坚果云兼容）") {
            HStack {
                Text("上次同步：\(state.settings.webdavLastSyncAt.map(AriaFormatting.formatRelativeOrDate) ?? "从未同步")")
                    .font(.caption)
                    .foregroundStyle(.secondary)
                Spacer()
                Button("填入坚果云默认地址") {
                    webdavUrl = "https://dav.jianguoyun.com/dav/"
                    webdavRemotePath = "Aria/aria-backup.json"
                    persistWebDAVDrafts(silent: false)
                }
                .glassButtonStyle()
                .controlSize(.small)
            }

            TextField("WebDAV 服务器地址", text: $webdavUrl)
                .onSubmit { persistWebDAVDrafts(silent: false) }
            TextField("用户名（邮箱）", text: $webdavUsername)
                .onSubmit { persistWebDAVDrafts(silent: false) }
            SecureField("应用专用密码", text: $webdavPassword)
                .onSubmit { persistWebDAVDrafts(silent: false) }
            TextField("远程路径", text: $webdavRemotePath)
                .onSubmit { persistWebDAVDrafts(silent: false) }

            VStack(alignment: .leading, spacing: 8) {
                Text("备份内容范围")
                    .font(.subheadline.weight(.medium))
                ViewThatFits(in: .horizontal) {
                    HStack(spacing: 16) {
                        backupScopeToggles
                    }
                    VStack(alignment: .leading, spacing: 8) {
                        backupScopeToggles
                    }
                }
                .toggleStyle(.checkbox)
            }

            Picker("恢复模式", selection: $importMode) {
                Text("合并保留").tag(BackupImportMode.merge)
                Text("完全覆盖").tag(BackupImportMode.replace)
            }
            .pickerStyle(.segmented)

            Toggle("导出/上传包含 WebDAV 账号密码", isOn: $includeCredentialsInBackup)
            Toggle("恢复时保留本地凭据", isOn: $preserveLocalCredentials)

            ViewThatFits(in: .horizontal) {
                HStack(spacing: 8) {
                    webdavActionButtons
                }
                VStack(alignment: .leading, spacing: 8) {
                    webdavActionButtons
                }
            }
            .disabled(isWebDAVBusy)

            ViewThatFits(in: .horizontal) {
                HStack(spacing: 8) {
                    backupFileButtons
                }
                VStack(alignment: .leading, spacing: 8) {
                    backupFileButtons
                }
            }
            .disabled(isWebDAVBusy)

            if isWebDAVBusy {
                HStack(spacing: 6) {
                    ProgressView()
                        .controlSize(.small)
                    Text(webdavBusyMessage)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
            }

            if !webdavStatus.isEmpty {
                Label(
                    webdavStatus,
                    systemImage: webdavStatusIsError ? "exclamationmark.triangle.fill" : "info.circle.fill"
                )
                .font(.caption)
                .foregroundStyle(webdavStatusIsError ? .orange : .secondary)
                .textSelection(.enabled)
            }

            if let preview = inspectedBackup {
                VStack(alignment: .leading, spacing: 8) {
                    HStack {
                        Label("云端备份预览", systemImage: "doc.text.magnifyingglass")
                            .font(.subheadline.weight(.semibold))
                        Spacer()
                        Button("收起") {
                            inspectedBackup = nil
                        }
                        .buttonStyle(.borderless)
                        .font(.caption)
                    }

                    Text("版本：v\(preview.appVersion.isEmpty ? "未知" : preview.appVersion) · 导出时间：\(AriaFormatting.formatRelativeOrDate(preview.exportedAt))")
                        .font(.caption)
                        .foregroundStyle(.secondary)

                    Text("包含：音源 \(preview.sourcesCount) 个 · 歌单 \(preview.playlistsCount) 个（共 \(preview.playlistTracksCount) 首）· 快捷歌单 \(preview.quickPlaylistsCount) 个 · 我喜欢 \(preview.favoritesCount) 首 · 应用设置 \(preview.hasSettings ? "有" : "无") · WebDAV 凭据 \(preview.hasWebdavCredentials ? "有" : "无")")
                        .font(.caption)
                        .foregroundStyle(.secondary)

                    HStack {
                        Button("按当前选项恢复此云端备份") {
                            requestRestoreBackup()
                        }
                        .glassButtonStyle(prominent: true)
                        .controlSize(.small)
                        .disabled(isWebDAVBusy)
                    }
                }
                .padding(10)
                .background(.quaternary.opacity(0.45), in: RoundedRectangle(cornerRadius: 10, style: .continuous))
            }
        }
        .id("webdav")
        }
    }

    @ViewBuilder
    private var backupScopeToggles: some View {
        Toggle("自定义音源", isOn: $backupScopes.sources)
        Toggle("应用设置", isOn: $backupScopes.settings)
        Toggle("自建歌单", isOn: $backupScopes.playlists)
        Toggle("快捷歌单", isOn: $backupScopes.quickPlaylists)
        Toggle("我喜欢的", isOn: $backupScopes.favorites)
    }

    @ViewBuilder
    private var webdavActionButtons: some View {
        Button("保存配置") {
            persistWebDAVDrafts(silent: false)
        }
        .glassButtonStyle()

        Button("测试连接") {
            testWebDAV()
        }
        .glassButtonStyle()

        Button("预览云端备份") {
            inspectWebDAV()
        }
        .glassButtonStyle()

        Button("上传到云端") {
            uploadWebDAV()
        }
        .glassButtonStyle(prominent: true)

        Button("从云端恢复") {
            requestRestoreBackup()
        }
        .glassButtonStyle()
    }

    @ViewBuilder
    private var backupFileButtons: some View {
        Button("导出 JSON 文件") {
            exportBackupFile()
        }
        .glassButtonStyle()

        Button("导入 JSON 文件") {
            requestRestoreBackup(localFile: true)
        }
        .glassButtonStyle()
    }

    // MARK: - 快捷键与关于

    private var shortcutsAndAboutForm: some View {
        GlassScreen(heading: "快捷键与关于", description: "软件版本更新检查与全局快捷键说明") {
            updaterSection
            shortcutsSection
        }
    }

    private var shortcutsSection: some View {
        GlassSettingsGroup(title: "快捷键参考") {
            shortcutRow(keys: "Space / ⌘P", description: "播放 / 暂停")
            shortcutRow(keys: "← / →", description: "快退 / 快进 5 秒")
            shortcutRow(keys: "⌘← / ⌘→", description: "上一首 / 下一首")
            shortcutRow(keys: "⌘↑ / ⌘↓", description: "增大 / 减小音量")
            shortcutRow(keys: "⌘M", description: "静音 / 取消静音")
            shortcutRow(keys: "Esc", description: "收起播放页")
            shortcutRow(keys: "⌘L", description: "打开 / 收起播放页")
            shortcutRow(keys: "⌘,", description: "打开设置")
        }
        .id("shortcuts")
    }

    private func shortcutRow(keys: String, description: String) -> some View {
        HStack {
            Text(description)
                .font(.subheadline)
            Spacer()
            Text(keys)
                .font(.caption.monospaced().weight(.medium))
                .padding(.horizontal, 8)
                .padding(.vertical, 3)
                .background(.quaternary, in: RoundedRectangle(cornerRadius: 5, style: .continuous))
        }
    }

    // MARK: - Helpers

    private var accentColorBinding: Binding<String> {
        Binding(
            get: { AriaAppInfo.normalizeAccentKey(state.settings.accentColor) },
            set: { newValue in
                var updated = state.settings
                updated.accentColor = AriaAppInfo.normalizeAccentKey(newValue)
                state.saveSettings(updated)
            }
        )
    }

    private func settingBinding<Value>(_ keyPath: WritableKeyPath<AppSettings, Value>) -> Binding<Value> {
        Binding(
            get: { state.settings[keyPath: keyPath] },
            set: { newValue in
                var updated = state.settings
                updated[keyPath: keyPath] = newValue
                state.saveSettings(updated)
                if keyPath == \.cacheMaxMb || keyPath == \.cacheEnabled || keyPath == \.libraryDownloadCacheEnabled {
                    refreshCacheStats()
                }
            }
        )
    }

    private func restoreDefaultLyricAppearance() {
        let defaults = AppSettings()
        var updated = state.settings
        updated.lyricFontSize = defaults.lyricFontSize
        updated.lyricLineGap = defaults.lyricLineGap
        updated.lyricBlurStrength = defaults.lyricBlurStrength
        updated.lyricAlign = defaults.lyricAlign
        updated.lyricAnchorOffset = defaults.lyricAnchorOffset
        updated.lyricActiveScale = defaults.lyricActiveScale
        updated.lyricDimStrength = defaults.lyricDimStrength
        state.saveSettings(updated)
    }

    private func requestRestoreBackup(localFile: Bool = false) {
        restoreFromLocalFile = localFile
        if importMode == .replace {
            pendingConfirmation = .replaceRestore
        } else if localFile {
            importBackupFile()
        } else {
            downloadWebDAV()
        }
    }

    private func performConfirmedAction(_ confirmation: SettingsConfirmation?) {
        switch confirmation {
        case .clearAudioCache:
            state.clearCache(scope: "audio")
            refreshCacheStats()
        case .clearLyricCache:
            state.clearCache(scope: "lyrics")
            refreshCacheStats()
        case .clearLibraryCache:
            state.clearCache(scope: "library_downloads")
            refreshCacheStats()
        case .replaceRestore:
            if restoreFromLocalFile {
                importBackupFile()
            } else {
                downloadWebDAV()
            }
        case nil:
            break
        }
    }

    private func validHttpUrl(_ raw: String) -> URL? {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let url = URL(string: trimmed),
              let scheme = url.scheme?.lowercased(),
              scheme == "http" || scheme == "https" else {
            return nil
        }
        return url
    }

    private func refreshCacheStats() {
        cacheStats = state.cache.stats(settings: state.settings)
    }

    private func pickDownloadDirectory() {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.allowsMultipleSelection = false
        panel.canCreateDirectories = true
        panel.prompt = "选择下载目录"
        if panel.runModal() == .OK, let url = panel.url {
            var updated = state.settings
            updated.downloadDir = url.path
            state.saveSettings(updated)
            state.showToast("已更新下载目录")
        }
    }

    private func openDownloadDirectory() {
        let dirUrl = URL(fileURLWithPath: state.settings.downloadDir, isDirectory: true)
        try? FileManager.default.createDirectory(at: dirUrl, withIntermediateDirectories: true)
        NSWorkspace.shared.open(dirUrl)
    }

    private func chooseCacheLocation() {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.allowsMultipleSelection = false
        panel.canCreateDirectories = true
        panel.prompt = "选择缓存位置"
        panel.message = "选择 Aria 缓存存放目录，已有缓存会自动迁移过去"
        if panel.runModal() == .OK, let url = panel.url {
            applyCacheLocation(url)
        }
    }

    private func applyCacheLocation(_ root: URL?) {
        let result = state.relocateCache(to: root)
        refreshCacheStats()
        if result.failed > 0 {
            state.showToast("已迁移 \(result.moved) 个缓存文件，\(result.failed) 个失败（可能在占用中）")
        } else if root == nil {
            state.showToast("已恢复默认缓存位置，迁移 \(result.moved) 个文件")
        } else {
            state.showToast("缓存位置已更新，迁移 \(result.moved) 个文件")
        }
    }

    private func syncWebDAVDraftsFromState() {
        webdavDraftsLoaded = false
        webdavUrl = state.settings.webdavUrl
        webdavUsername = state.settings.webdavUsername
        webdavPassword = state.settings.webdavPassword
        webdavRemotePath = state.settings.webdavRemotePath
        webdavDraftsLoaded = true
    }

    private func scheduleDebouncedWebDAVSave() {
        webdavSaveTask?.cancel()
        webdavSaveTask = Task {
            try? await Task.sleep(nanoseconds: 450_000_000)
            guard !Task.isCancelled else { return }
            persistWebDAVDrafts(silent: true)
        }
    }

    private func persistWebDAVDrafts(silent: Bool) {
        webdavSaveTask?.cancel()
        var updated = state.settings
        updated.webdavUrl = webdavUrl.trimmingCharacters(in: .whitespacesAndNewlines)
        updated.webdavUsername = webdavUsername.trimmingCharacters(in: .whitespacesAndNewlines)
        updated.webdavPassword = webdavPassword
        updated.webdavRemotePath = webdavRemotePath.trimmingCharacters(in: .whitespacesAndNewlines)
        state.saveSettings(updated)
        if !silent {
            webdavStatusIsError = false
            webdavStatus = "已保存 WebDAV 配置"
            state.showToast("已保存 WebDAV 配置")
        }
    }

    private func currentWebDAVConfig() -> WebDavConfig {
        WebDavConfig(
            url: webdavUrl.trimmingCharacters(in: .whitespacesAndNewlines),
            username: webdavUsername.trimmingCharacters(in: .whitespacesAndNewlines),
            password: webdavPassword,
            remotePath: webdavRemotePath.trimmingCharacters(in: .whitespacesAndNewlines)
        )
    }

    private func testWebDAV() {
        persistWebDAVDrafts(silent: true)
        let config = currentWebDAVConfig()
        isWebDAVBusy = true
        webdavBusyMessage = "正在测试 WebDAV 连接…"
        Task {
            defer {
                isWebDAVBusy = false
                webdavBusyMessage = ""
            }
            do {
                let res = try await state.backupService.testWebDAV(config: config)
                webdavStatusIsError = false
                if let bytes = res.remoteBytes {
                    webdavStatus = "\(res.message)（\(AriaFormatting.formatBytes(bytes))）"
                } else {
                    webdavStatus = res.message
                }
            } catch {
                webdavStatusIsError = true
                webdavStatus = "测试失败：\(error.localizedDescription)"
            }
        }
    }

    private func inspectWebDAV() {
        persistWebDAVDrafts(silent: true)
        let config = currentWebDAVConfig()
        isWebDAVBusy = true
        webdavBusyMessage = "正在读取云端备份信息…"
        Task {
            defer {
                isWebDAVBusy = false
                webdavBusyMessage = ""
            }
            do {
                let preview = try await state.backupService.inspectWebDAV(config: config)
                inspectedBackup = preview
                webdavStatusIsError = false
                webdavStatus = "已读取云端备份预览（歌单 \(preview.playlistsCount) 个，快捷歌单 \(preview.quickPlaylistsCount) 个，收藏 \(preview.favoritesCount) 首，音源 \(preview.sourcesCount) 个）"
            } catch {
                webdavStatusIsError = true
                webdavStatus = "预览云端备份失败：\(error.localizedDescription)"
            }
        }
    }

    private func uploadWebDAV() {
        persistWebDAVDrafts(silent: true)
        let config = currentWebDAVConfig()
        let scopes = backupScopes
        let includeCreds = includeCredentialsInBackup
        isWebDAVBusy = true
        webdavBusyMessage = "正在上传备份到云端…"
        Task {
            defer {
                isWebDAVBusy = false
                webdavBusyMessage = ""
            }
            do {
                let ts = try await state.backupService.uploadWebDAV(
                    storage: state.storage,
                    config: config,
                    scopes: scopes,
                    includeCredentials: includeCreds
                )
                state.reloadFromStorage()
                syncWebDAVDraftsFromState()
                webdavStatusIsError = false
                webdavStatus = "已成功上传到 WebDAV（\(AriaFormatting.formatRelativeOrDate(ts))）"
                state.showToast("已上传云端备份")
            } catch {
                webdavStatusIsError = true
                webdavStatus = "上传失败：\(error.localizedDescription)"
            }
        }
    }

    private func downloadWebDAV() {
        persistWebDAVDrafts(silent: true)
        let config = currentWebDAVConfig()
        let scopes = backupScopes
        let mode = importMode
        let preserveCreds = preserveLocalCredentials
        isWebDAVBusy = true
        webdavBusyMessage = "正在从云端拉取并恢复…"
        Task {
            defer {
                isWebDAVBusy = false
                webdavBusyMessage = ""
            }
            do {
                let ts = try await state.backupService.downloadWebDAV(
                    storage: state.storage,
                    config: config,
                    scopes: scopes,
                    mode: mode,
                    preserveCredentials: preserveCreds
                )
                state.reloadFromStorage()
                syncWebDAVDraftsFromState()
                inspectedBackup = nil
                webdavStatusIsError = false
                let modeLabel = mode == .replace ? "覆盖" : "合并"
                webdavStatus = "已从 WebDAV \(modeLabel)恢复（\(AriaFormatting.formatRelativeOrDate(ts))）"
                state.showToast("已从云端\(modeLabel)恢复数据")
            } catch {
                webdavStatusIsError = true
                webdavStatus = "拉取失败：\(error.localizedDescription)"
            }
        }
    }

    private func exportBackupFile() {
        persistWebDAVDrafts(silent: true)
        let panel = NSSavePanel()
        panel.nameFieldStringValue = "aria-backup.json"
        panel.allowedContentTypes = [.json]
        guard panel.runModal() == .OK, let url = panel.url else { return }

        do {
            let json = try state.backupService.exportJSON(
                storage: state.storage,
                scopes: backupScopes,
                includeCredentials: includeCredentialsInBackup
            )
            guard let data = json.data(using: .utf8) else {
                throw MusicSourceError.invalidResponse("导出 JSON 编码失败")
            }
            try data.write(to: url, options: .atomic)
            webdavStatusIsError = false
            webdavStatus = "已导出备份文件到：\(url.lastPathComponent)"
            state.showToast("已导出备份文件")
        } catch {
            webdavStatusIsError = true
            webdavStatus = "导出失败：\(error.localizedDescription)"
            state.showToast("导出失败：\(error.localizedDescription)")
        }
    }

    private func importBackupFile() {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.json]
        guard panel.runModal() == .OK, let url = panel.url else { return }

        do {
            let text = try String(contentsOf: url, encoding: .utf8)
            let bundle = try state.backupService.parseBundle(text)
            try state.backupService.applyBundle(
                storage: state.storage,
                bundle: bundle,
                scopes: backupScopes,
                mode: importMode,
                preserveCredentials: preserveLocalCredentials
            )
            state.reloadFromStorage()
            syncWebDAVDraftsFromState()
            webdavStatusIsError = false
            let modeLabel = importMode == .replace ? "覆盖" : "合并"
            webdavStatus = "已从「\(url.lastPathComponent)」\(modeLabel)恢复备份"
            state.showToast("已恢复备份数据")
        } catch {
            webdavStatusIsError = true
            webdavStatus = "导入失败：\(error.localizedDescription)"
            state.showToast("导入失败：\(error.localizedDescription)")
        }
    }
}

// MARK: - Cache Entries Manager Sheet

private struct CacheEntriesSheet: View {
    @Environment(AriaAppState.self) private var state
    @Environment(\.dismiss) private var dismiss

    @State private var entries: [CachedAudioEntry] = []
    @State private var filterText = ""
    let onChanged: () -> Void

    private var filteredEntries: [CachedAudioEntry] {
        let q = filterText.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard !q.isEmpty else { return entries }
        return entries.filter {
            $0.track.name.lowercased().contains(q)
                || $0.track.artist.lowercased().contains(q)
                || $0.actualQuality.lowercased().contains(q)
        }
    }

    private var totalBytes: UInt64 {
        entries.reduce(0) { $0 + $1.sizeBytes }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack {
                VStack(alignment: .leading, spacing: 3) {
                    Text("管理音频缓存条目")
                        .font(.title2.bold())
                    Text("共 \(entries.count) 条 · 占用 \(AriaFormatting.formatBytes(totalBytes))")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                Spacer()
                TextField("筛选歌曲或音质…", text: $filterText)
                    .textFieldStyle(.roundedBorder)
                    .frame(width: 200)
                Button("完成") {
                    dismiss()
                }
                .glassButtonStyle(prominent: true)
            }

            if filteredEntries.isEmpty {
                ContentUnavailableView(
                    entries.isEmpty ? "暂无音频缓存" : "没有匹配的缓存条目",
                    systemImage: "internaldrive",
                    description: Text(entries.isEmpty ? "播放歌曲后会自动缓存到本地磁盘" : "请尝试调整筛选关键词")
                )
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                List {
                    ForEach(filteredEntries) { entry in
                        HStack(spacing: 12) {
                            VStack(alignment: .leading, spacing: 3) {
                                HStack(spacing: 6) {
                                    Text(entry.track.name)
                                        .font(.body.weight(.medium))
                                        .lineLimit(1)
                                    Text(AriaFormatting.sourceLabel(entry.actualSource))
                                        .font(.caption2)
                                        .padding(.horizontal, 5)
                                        .padding(.vertical, 1)
                                        .background(.quaternary, in: RoundedRectangle(cornerRadius: 4))
                                    Text(entry.actualQuality.uppercased())
                                        .font(.caption2.weight(.semibold))
                                        .padding(.horizontal, 5)
                                        .padding(.vertical, 1)
                                        .background(state.accentSwiftColor.opacity(0.15), in: RoundedRectangle(cornerRadius: 4))
                                        .foregroundStyle(state.accentSwiftColor)
                                }
                                Text("\(entry.track.artist) · 播放 \(entry.playCount) 次 · 上次访问：\(AriaFormatting.formatRelativeOrDate(entry.lastAccessedAt))")
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                                    .lineLimit(1)
                            }

                            Spacer()

                            Text(AriaFormatting.formatBytes(entry.sizeBytes))
                                .font(.caption.monospacedDigit())
                                .foregroundStyle(.secondary)

                            Button(role: .destructive) {
                                state.cache.deleteAudioEntry(cacheKey: entry.cacheKey)
                                reloadEntries()
                                onChanged()
                            } label: {
                                Image(systemName: "trash")
                            }
                            .buttonStyle(.borderless)
                            .help("删除此缓存条目")
                        }
                        .padding(.vertical, 4)
                    }
                }
                .listStyle(.inset)
            }
        }
        .padding(20)
        .frame(minWidth: 640, minHeight: 440)
        .onAppear {
            reloadEntries()
        }
    }

    private func reloadEntries() {
        entries = state.cache.listAudioEntries()
    }
}
