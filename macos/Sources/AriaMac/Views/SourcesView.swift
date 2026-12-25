import AppKit
import GlassDesign
import SwiftUI
import UniformTypeIdentifiers

struct SourcesView: View {
    @Environment(AriaAppState.self) private var state
    @Environment(\.glassTheme) private var theme
    @State private var urlInput = ""
    @State private var scriptText = ""

    var body: some View {
        GlassScreen(
            heading: "自定义音源 (LX Music v2)",
            description: "支持原生 JavaScriptCore 沙盒运行，与 Windows 端 lx-runtime 完全兼容"
        ) {
            GlassSettingsGroup(title: "导入自定义音源 (.js)") {
                HStack(spacing: GlassSpacing.s3) {
                    GlassTextField(
                        text: $urlInput,
                        placeholder: "输入 .js 音源链接…",
                        icon: GlassGeneratedTokens.IconKey.globe,
                        onSubmit: {
                            let url = urlInput.trimmingCharacters(in: .whitespacesAndNewlines)
                            guard !url.isEmpty, !state.isImportingLxSource else { return }
                            state.importLxFromUrl(url)
                            urlInput = ""
                        }
                    )
                    Button {
                        let url = urlInput.trimmingCharacters(in: .whitespacesAndNewlines)
                        guard !url.isEmpty else { return }
                        state.importLxFromUrl(url)
                        urlInput = ""
                    } label: {
                        if state.isImportingLxSource {
                            HStack(spacing: GlassSpacing.s3) {
                                GlassSpinner(size: 13)
                                Text("导入中…")
                            }
                        } else {
                            Text("URL 导入")
                        }
                    }
                    .glassButtonStyle(prominent: true)
                    .disabled(
                        urlInput.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                            || state.isImportingLxSource
                    )

                    Button("选择本地 .js 文件") { pickLocalScript() }
                        .glassButtonStyle()
                }

                GlassTextArea(
                    text: $scriptText,
                    placeholder: "在此粘贴 LX Music v2 自定义音源脚本 (.js)…",
                    minHeight: 120
                )
                .font(GlassTypography.mono)

                HStack {
                    Text("通过 URL、本地文件或脚本内容导入")
                        .font(GlassTypography.caption)
                        .foregroundStyle(theme.colors.textSecondary)
                    Spacer()
                    Button("从文本导入") {
                        state.importLxFromText(scriptText)
                        scriptText = ""
                    }
                    .glassButtonStyle(prominent: true)
                    .disabled(scriptText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                }
            }

            GlassSettingsGroup(title: "已导入音源 (\(state.lxSources.count))") {
                if !state.settings.effectiveLxSourceIds.isEmpty {
                    HStack {
                        Spacer()
                        Button("全部停用") {
                            state.disableAllLxSources()
                        }
                        .glassButtonStyle()
                        .controlSize(.small)
                    }
                }

                if state.lxSources.isEmpty {
                    GlassEmptyState(
                        icon: GlassGeneratedTokens.IconKey.puzzle,
                        title: "暂未导入自定义音源",
                        description: "可通过上方 URL、本地 .js 文件或粘贴脚本文本导入"
                    )
                } else {
                    VStack(spacing: GlassSpacing.s4) {
                        ForEach(Array(state.lxSources.enumerated()), id: \.element.id) { index, src in
                            sourceRow(src, index: index)
                            if index < state.lxSources.count - 1 {
                                GlassDivider()
                            }
                        }
                    }
                }
            }
        }
    }

    private func sourceRow(_ src: LxSourceMeta, index: Int) -> some View {
        let activeIds = state.settings.effectiveLxSourceIds
        let active = activeIds.contains(src.id)
        let isPrimary = activeIds.first == src.id
        let initRes = state.lxInitResults[src.id]
        let homepageUrl = validHttpUrl(src.homepage)
        let hasRemoteOrigin = validHttpUrl(src.originUrl) != nil

        return VStack(alignment: .leading, spacing: GlassSpacing.s5) {
            HStack(alignment: .top, spacing: GlassSpacing.s6) {
                GlassToggleSwitch(isOn: Binding(
                    get: { active },
                    set: { _ in state.toggleLxSource(src.id) }
                ))
                .padding(.top, 2)

                VStack(alignment: .leading, spacing: GlassSpacing.s2) {
                    HStack(spacing: GlassSpacing.s3) {
                        Text(src.name)
                            .font(GlassTypography.subheadline.weight(.semibold))
                            .foregroundStyle(theme.colors.textPrimary)

                        Text("v\(src.version)")
                            .font(GlassTypography.caption)
                            .monospacedDigit()
                            .foregroundStyle(theme.colors.textSecondary)

                        if isPrimary {
                            GlassBadge("主音源", variant: .accent)
                        }

                        statusBadge(active: active, initRes: initRes)
                    }

                    if let initRes, active, initRes.ok, !initRes.platforms.isEmpty {
                        HStack(spacing: GlassSpacing.s2) {
                            ForEach(initRes.platforms, id: \.self) { platform in
                                PlatformSourceBadge(source: platform, branded: true)
                            }
                        }
                    }

                    HStack(spacing: GlassSpacing.s5) {
                        if !src.author.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                            Text("作者：\(src.author)")
                                .font(GlassTypography.caption)
                                .foregroundStyle(theme.colors.textSecondary)
                        }
                        if let homepageUrl {
                            Link("主页", destination: homepageUrl)
                                .font(GlassTypography.caption)
                        }
                        if let origin = src.originUrl?.trimmingCharacters(in: .whitespacesAndNewlines), !origin.isEmpty {
                            Text(origin)
                                .font(GlassTypography.caption)
                                .foregroundStyle(theme.colors.textTertiary)
                                .lineLimit(1)
                                .truncationMode(.middle)
                        }
                    }

                    if !src.description.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                        Text(src.description)
                            .font(GlassTypography.caption)
                            .foregroundStyle(theme.colors.textSecondary)
                            .lineLimit(2)
                    }
                }

                Spacer(minLength: GlassSpacing.s4)
            }

            HStack(spacing: GlassSpacing.s4) {
                Button("上移") {
                    var ids = state.lxSources.map(\.id)
                    ids.swapAt(index, index - 1)
                    state.reorderLxSources(ids)
                }
                .glassButtonStyle()
                .disabled(index == 0)

                Button("下移") {
                    var ids = state.lxSources.map(\.id)
                    ids.swapAt(index, index + 1)
                    state.reorderLxSources(ids)
                }
                .glassButtonStyle()
                .disabled(index >= state.lxSources.count - 1)

                Button("设为主音源") {
                    state.setPrimaryLxSource(src.id)
                }
                .glassButtonStyle()
                .disabled(isPrimary)

                Button {
                    state.testLxSource(src.id)
                } label: {
                    if state.probingSourceId == src.id {
                        HStack(spacing: GlassSpacing.s2) {
                            GlassSpinner(size: 12)
                            Text("测试中")
                        }
                    } else {
                        Text("测试")
                    }
                }
                .glassButtonStyle()
                .disabled(state.probingSourceId != nil)

                if hasRemoteOrigin {
                    Button("从 URL 更新") {
                        state.refreshLxSource(src.id)
                    }
                    .glassButtonStyle()
                }

                Spacer()

                Button("移除", role: .destructive) {
                    state.removeLxSource(src.id)
                }
                .glassButtonStyle()
            }
            .controlSize(.small)
            .padding(.leading, 44)
        }
    }

    @ViewBuilder
    private func statusBadge(active: Bool, initRes: LxInitResult?) -> some View {
        if !active {
            GlassBadge("已停用", variant: .default)
        } else if let initRes {
            if initRes.ok {
                GlassBadge("已就绪", variant: .success)
            } else {
                GlassBadge(initRes.error ?? "未就绪", variant: .warning)
            }
        } else {
            GlassBadge("待加载", variant: .default)
        }
    }

    private func validHttpUrl(_ raw: String?) -> URL? {
        guard let trimmed = raw?.trimmingCharacters(in: .whitespacesAndNewlines),
              !trimmed.isEmpty,
              let url = URL(string: trimmed),
              let scheme = url.scheme?.lowercased(),
              scheme == "http" || scheme == "https" else {
            return nil
        }
        return url
    }

    private func pickLocalScript() {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.javaScript, .plainText]
        if panel.runModal() == .OK, let url = panel.url {
            do {
                let text = try String(contentsOf: url, encoding: .utf8)
                state.importLxFromText(text, originUrl: url.lastPathComponent)
            } catch {
                state.showToast("读取脚本失败：\(error.localizedDescription)")
            }
        }
    }
}
