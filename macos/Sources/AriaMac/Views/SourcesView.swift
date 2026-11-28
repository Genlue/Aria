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
                        HStack {
                            TextField("输入 .js 音源链接…", text: $urlInput)
                                .textFieldStyle(.roundedBorder)
                            Button("URL 导入") {
                                state.importLxFromUrl(urlInput)
                                urlInput = ""
                            }
                            .buttonStyle(.borderedProminent)
                            .disabled(urlInput.trimmingCharacters(in: .whitespaces).isEmpty)

                            Button("选择本地 .js 文件") { pickLocalScript() }
                                .buttonStyle(.bordered)
                        }

                        TextEditor(text: $scriptText)
                            .font(.system(.caption, design: .monospaced))
                            .frame(height: 110)
                            .overlay(RoundedRectangle(cornerRadius: 6).stroke(.quaternary))

                        HStack {
                            Text("支持原生 JavaScriptCore 沙盒运行，与 Windows 端 lx-runtime 完全兼容")
                                .font(.caption)
                                .foregroundStyle(.secondary)
                            Spacer()
                            Button("从文本导入") {
                                state.importLxFromText(scriptText)
                                scriptText = ""
                            }
                            .disabled(scriptText.trimmingCharacters(in: .whitespaces).isEmpty)
                        }
                    }
                    .padding(8)
                }

                GroupBox("已导入音源 (\(state.lxSources.count))") {
                    if state.lxSources.isEmpty {
                        Text("暂未导入自定义音源").foregroundStyle(.secondary).padding(12)
                    } else {
                        VStack(spacing: 10) {
                            ForEach(state.lxSources) { src in
                                let active = state.settings.effectiveLxSourceIds.contains(src.id)
                                let initRes = state.lxInitResults[src.id]
                                HStack {
                                    Toggle("", isOn: Binding(
                                        get: { active },
                                        set: { _ in state.toggleLxSource(src.id) }
                                    ))
                                    .labelsHidden()

                                    VStack(alignment: .leading, spacing: 3) {
                                        HStack {
                                            Text(src.name).font(.headline)
                                            Text("v\(src.version)").font(.caption).foregroundStyle(.secondary)
                                            if let initRes {
                                                Text(initRes.ok ? "已就绪 (\(initRes.platforms.joined(separator: ",")))" : (initRes.error ?? "未就绪"))
                                                    .font(.caption)
                                                    .foregroundStyle(initRes.ok ? .green : .orange)
                                            }
                                        }
                                        if !src.description.isEmpty {
                                            Text(src.description).font(.caption).foregroundStyle(.secondary)
                                        }
                                    }
                                    Spacer()
                                    Button("移除", role: .destructive) {
                                        state.removeLxSource(src.id)
                                    }
                                    .buttonStyle(.bordered)
                                }
                                Divider()
                            }
                        }
                        .padding(8)
                    }
                }
            }
            .padding(24)
        }
    }

    private func pickLocalScript() {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.javaScript, .plainText]
        if panel.runModal() == .OK, let url = panel.url,
           let text = try? String(contentsOf: url, encoding: .utf8) {
            state.importLxFromText(text, originUrl: url.lastPathComponent)
        }
    }
}
