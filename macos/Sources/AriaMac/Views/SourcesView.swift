import AppKit
import SwiftUI
import UniformTypeIdentifiers

struct SourcesView: View {
    @Environment(AriaAppState.self) private var state
    @State private var urlInput = ""
    @State private var scriptText = ""

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 20) {
                Text("自定义音源 (LX Music v2)")
                    .font(.largeTitle.bold())

                GroupBox("导入自定义音源 (.js)") {
                    VStack(alignment: .leading, spacing: 12) {
                        HStack(spacing: 10) {
                            TextField("输入 .js 音源链接…", text: $urlInput)
                                .textFieldStyle(.roundedBorder)
                            Button {
                                let url = urlInput.trimmingCharacters(in: .whitespacesAndNewlines)
                                guard !url.isEmpty else { return }
                                state.importLxFromUrl(url)
                                urlInput = ""
                            } label: {
                                if state.isImportingLxSource {
                                    HStack(spacing: 6) {
                                        ProgressView()
                                            .controlSize(.small)
                                        Text("导入中…")
                                    }
                                } else {
                                    Text("URL 导入")
                                }
                            }
                            .buttonStyle(.borderedProminent)
                            .disabled(
                                urlInput.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                                    || state.isImportingLxSource
                            )

                            Button("选择本地 .js 文件") { pickLocalScript() }
                                .buttonStyle(.bordered)
                        }

                        ZStack(alignment: .topLeading) {
                            TextEditor(text: $scriptText)
                                .font(.system(.caption, design: .monospaced))
                                .scrollContentBackground(.hidden)
                                .padding(6)

                            if scriptText.isEmpty {
                                Text("在此粘贴 LX Music v2 自定义音源脚本 (.js)…")
                                    .font(.system(.caption, design: .monospaced))
                                    .foregroundStyle(.tertiary)
                                    .padding(.horizontal, 11)
                                    .padding(.vertical, 10)
                                    .allowsHitTesting(false)
                            }
                        }
                        .frame(height: 120)
                        .background(Color.primary.opacity(0.03), in: RoundedRectangle(cornerRadius: 6, style: .continuous))
                        .overlay(RoundedRectangle(cornerRadius: 6, style: .continuous).stroke(.quaternary))

                        HStack {
                            Text("支持原生 JavaScriptCore 沙盒运行，与 Windows 端 lx-runtime 完全兼容")
                                .font(.caption)
                                .foregroundStyle(.secondary)
                            Spacer()
                            Button("从文本导入") {
                                state.importLxFromText(scriptText)
                                scriptText = ""
                            }
                            .buttonStyle(.borderedProminent)
                            .disabled(scriptText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                        }
                    }
                    .padding(8)
                }

                GroupBox {
                    if state.lxSources.isEmpty {
                        Text("暂未导入自定义音源")
                            .foregroundStyle(.secondary)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(12)
                    } else {
                        VStack(spacing: 12) {
                            ForEach(Array(state.lxSources.enumerated()), id: \.element.id) { index, src in
                                sourceRow(src, index: index)
                                if index < state.lxSources.count - 1 {
                                    Divider()
                                }
                            }
                        }
                        .padding(8)
                    }
                } label: {
                    HStack {
                        Text("已导入音源 (\(state.lxSources.count))")
                        Spacer()
                        if !state.settings.effectiveLxSourceIds.isEmpty {
                            Button("全部停用") {
                                state.disableAllLxSources()
                            }
                            .buttonStyle(.bordered)
                            .controlSize(.small)
                        }
                    }
                }
            }
            .padding(.horizontal, 24)
            .padding(.bottom, 24)
            .padding(.top, 16)
        }
    }

    private func sourceRow(_ src: LxSourceMeta, index: Int) -> some View {
        let activeIds = state.settings.effectiveLxSourceIds
        let active = activeIds.contains(src.id)
        let isPrimary = activeIds.first == src.id
        let initRes = state.lxInitResults[src.id]
        let homepageUrl = validHttpUrl(src.homepage)
        let hasRemoteOrigin = validHttpUrl(src.originUrl) != nil

        return VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .top, spacing: 12) {
                Toggle("", isOn: Binding(
                    get: { active },
                    set: { _ in state.toggleLxSource(src.id) }
                ))
                .labelsHidden()
                .padding(.top, 2)

                VStack(alignment: .leading, spacing: 4) {
                    HStack(spacing: 8) {
                        Text(src.name)
                            .font(.headline)

                        Text("v\(src.version)")
                            .font(.caption.monospacedDigit())
                            .foregroundStyle(.secondary)

                        if isPrimary {
                            badge("主音源", foreground: state.accentSwiftColor, background: state.accentSwiftColor.opacity(0.16))
                        }

                        statusBadge(active: active, initRes: initRes)
                    }

                    HStack(spacing: 10) {
                        if !src.author.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                            Text("作者：\(src.author)")
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                        if let homepageUrl {
                            Link("主页", destination: homepageUrl)
                                .font(.caption)
                        }
                        if let origin = src.originUrl?.trimmingCharacters(in: .whitespacesAndNewlines), !origin.isEmpty {
                            Text(origin)
                                .font(.caption2)
                                .foregroundStyle(.tertiary)
                                .lineLimit(1)
                                .truncationMode(.middle)
                        }
                    }

                    if !src.description.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                        Text(src.description)
                            .font(.caption)
                            .foregroundStyle(.secondary)
                            .lineLimit(2)
                    }
                }

                Spacer(minLength: 8)
            }

            HStack(spacing: 8) {
                Button("上移") {
                    var ids = state.lxSources.map(\.id)
                    ids.swapAt(index, index - 1)
                    state.reorderLxSources(ids)
                }
                .buttonStyle(.bordered)
                .disabled(index == 0)

                Button("下移") {
                    var ids = state.lxSources.map(\.id)
                    ids.swapAt(index, index + 1)
                    state.reorderLxSources(ids)
                }
                .buttonStyle(.bordered)
                .disabled(index >= state.lxSources.count - 1)

                Button("设为主音源") {
                    state.setPrimaryLxSource(src.id)
                }
                .buttonStyle(.bordered)
                .disabled(isPrimary)

                Button {
                    state.testLxSource(src.id)
                } label: {
                    if state.probingSourceId == src.id {
                        HStack(spacing: 5) {
                            ProgressView()
                                .controlSize(.small)
                            Text("测试中")
                        }
                    } else {
                        Text("测试")
                    }
                }
                .buttonStyle(.bordered)
                .disabled(state.probingSourceId != nil)

                if hasRemoteOrigin {
                    Button("从 URL 更新") {
                        state.refreshLxSource(src.id)
                    }
                    .buttonStyle(.bordered)
                }

                Spacer()

                Button("移除", role: .destructive) {
                    state.removeLxSource(src.id)
                }
                .buttonStyle(.bordered)
            }
            .controlSize(.small)
            .padding(.leading, 30)
        }
    }

    @ViewBuilder
    private func statusBadge(active: Bool, initRes: LxInitResult?) -> some View {
        if !active {
            badge("已停用", foreground: .secondary, background: Color.secondary.opacity(0.14))
        } else if let initRes {
            if initRes.ok {
                let platformText = initRes.platforms.isEmpty
                    ? "通用"
                    : initRes.platforms.map { AriaFormatting.sourceLabel($0) }.joined(separator: "·")
                badge("已就绪 · \(platformText)", foreground: .green, background: Color.green.opacity(0.15))
            } else {
                badge(initRes.error ?? "未就绪", foreground: .orange, background: Color.orange.opacity(0.15))
            }
        } else {
            badge("待加载", foreground: .secondary, background: Color.secondary.opacity(0.14))
        }
    }

    private func badge(_ text: String, foreground: Color, background: Color) -> some View {
        Text(text)
            .font(.caption2.weight(.medium))
            .foregroundStyle(foreground)
            .padding(.horizontal, 7)
            .padding(.vertical, 2)
            .background(background, in: Capsule())
            .lineLimit(1)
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
