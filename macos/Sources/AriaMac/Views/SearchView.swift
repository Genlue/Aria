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
                .pickerStyle(.segmented)
                .frame(width: 340)
                .onChange(of: state.searchSource) { _, _ in
                    if !state.searchQuery.trimmingCharacters(in: .whitespaces).isEmpty {
                        state.performSearch()
                    }
                }
            }
            .padding(.horizontal, 24)
            .padding(.top, 24)

            if state.isSearching {
                ProgressView("正在全网聚合搜索…")
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else if state.searchResults.isEmpty {
                ContentUnavailableView(
                    "输入关键词开始搜索",
                    systemImage: "magnifyingglass",
                    description: Text("支持按歌名、歌手或专辑在顶部搜索框聚合检索四大平台")
                )
            } else {
                List {
                    ForEach(Array(state.searchResults.enumerated()), id: \.element.key) { idx, track in
                        TrackRowView(track: track, index: idx) {
                            state.playTracks(state.searchResults, startAt: idx)
                        }
                    }
                }
                .listStyle(.inset)
            }
        }
    }
}
