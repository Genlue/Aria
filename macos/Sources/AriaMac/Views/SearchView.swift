import SwiftUI

struct SearchView: View {
    @Environment(AriaAppState.self) private var state
    private let sources = [("all", "全平台"), ("wy", "网易云"), ("tx", "QQ音乐"), ("kg", "酷狗"), ("kw", "酷我")]

    var body: some View {
        @Bindable var bindable = state
        VStack(alignment: .leading, spacing: 14) {
            HStack {
                Text("搜索音乐")
                    .font(.largeTitle.bold())
                Spacer()
                Picker("音源", selection: $bindable.searchSource) {
                    ForEach(sources, id: \.0) { code, label in
                        Text(label).tag(code)
                    }
                }
                .labelsHidden()
                .pickerStyle(.segmented)
                .frame(width: 340)
                .onChange(of: state.searchSource) { _, newSource in
                    if state.settings.defaultSource != newSource {
                        var updated = state.settings
                        updated.defaultSource = newSource
                        state.saveSettings(updated)
                    }
                    if !state.searchQuery.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                        state.performSearch()
                    }
                }
            }
            .padding(.horizontal, 24)
            .padding(.top, 20)

            HStack(spacing: 10) {
                HStack(spacing: 6) {
                    Image(systemName: "magnifyingglass")
                        .foregroundStyle(.secondary)
                    TextField("搜索歌曲、歌手或专辑…", text: $bindable.searchQuery)
                        .textFieldStyle(.plain)
                        .onSubmit {
                            state.performSearch()
                        }
                    if !state.searchQuery.isEmpty {
                        Button {
                            state.searchQuery = ""
                        } label: {
                            Image(systemName: "xmark.circle.fill")
                                .foregroundStyle(.secondary)
                        }
                        .buttonStyle(.borderless)
                    }
                }
                .padding(.horizontal, 10)
                .padding(.vertical, 7)
                .background(.quaternary.opacity(0.6), in: RoundedRectangle(cornerRadius: 8, style: .continuous))

                Button("搜索") {
                    state.performSearch()
                }
                .buttonStyle(.borderedProminent)
                .disabled(state.searchQuery.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || state.isSearching)
            }
            .padding(.horizontal, 24)

            if state.isSearching {
                ProgressView("正在全网聚合搜索…")
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else if state.searchResults.isEmpty {
                ContentUnavailableView(
                    "输入关键词开始搜索",
                    systemImage: "magnifyingglass",
                    description: Text("支持按歌名、歌手或专辑在搜索框聚合检索四大平台")
                )
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                HStack(spacing: 12) {
                    Text("找到 \(state.searchResults.count) / \(state.searchTotal) 首")
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                    Spacer()
                    Button {
                        state.playTracks(state.searchResults, startAt: 0)
                    } label: {
                        Label("播放全部", systemImage: "play.fill")
                    }
                    .buttonStyle(.borderedProminent)
                }
                .padding(.horizontal, 24)

                List {
                    ForEach(Array(state.searchResults.enumerated()), id: \.element.key) { idx, track in
                        TrackRowView(track: track, index: idx) {
                            state.playTracks(state.searchResults, startAt: idx)
                        }
                    }

                    if state.hasMoreSearchResults {
                        HStack(spacing: 8) {
                            Spacer()
                            if state.isLoadingMoreSearch {
                                ProgressView()
                                    .controlSize(.small)
                                Text("正在加载更多…")
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                            } else {
                                Button("加载更多") {
                                    state.loadMoreSearchResults()
                                }
                                .buttonStyle(.bordered)
                            }
                            Spacer()
                        }
                        .padding(.vertical, 8)
                        .listRowSeparator(.hidden)
                    }
                }
                .listStyle(.inset)
            }
        }
    }
}
