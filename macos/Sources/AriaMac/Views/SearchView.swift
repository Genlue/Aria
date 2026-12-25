import GlassDesign
import SwiftUI

struct SearchView: View {
    @Environment(AriaAppState.self) private var state
    @Environment(\.glassTheme) private var theme
    private let sources: [PlatformSourceOption] = [
        .init(id: "all", label: "全平台"),
        .init(id: "wy", label: "网易云"),
        .init(id: "tx", label: "QQ音乐"),
        .init(id: "kg", label: "酷狗"),
        .init(id: "kw", label: "酷我"),
    ]

    private var loadableState: GlassLoadableState<[Track]> {
        if state.isSearching {
            return .loading
        }
        if state.searchResults.isEmpty {
            return .empty
        }
        return .ready(state.searchResults)
    }

    var body: some View {
        @Bindable var bindable = state
        GlassScreen(
            heading: "搜索音乐",
            description: "支持按歌名、歌手或专辑在网易云、QQ音乐、酷狗、酷我四大平台聚合检索"
        ) {
            GlassSettingsGroup(title: "检索条件") {
                PlatformSourceSegmented(
                    options: sources,
                    selection: $bindable.searchSource,
                    branded: true
                )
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

                HStack(spacing: GlassSpacing.s3) {
                    GlassSearchField(
                        text: $bindable.searchQuery,
                        placeholder: "搜索歌曲、歌手或专辑…",
                        onSubmit: {
                            state.performSearch()
                        }
                    )

                    Button("搜索") {
                        state.performSearch()
                    }
                    .glassButtonStyle(prominent: true)
                    .disabled(state.searchQuery.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || state.isSearching)
                }
            }

            GlassSettingsGroup(title: "搜索结果") {
                GlassLoadable(
                    state: loadableState,
                    emptyTitle: "输入关键词开始搜索",
                    emptyDescription: "支持按歌名、歌手或专辑聚合检索四大平台"
                ) { tracks in
                    VStack(alignment: .leading, spacing: GlassSpacing.s3) {
                        HStack(spacing: GlassSpacing.s3) {
                            Text("找到 \(tracks.count) / \(state.searchTotal) 首")
                                .font(GlassTypography.caption)
                                .foregroundStyle(theme.colors.textSecondary)
                            Spacer()
                            Button {
                                state.playTracks(tracks, startAt: 0)
                            } label: {
                                Label("播放全部", systemImage: "play.fill")
                            }
                            .glassButtonStyle(prominent: true)
                        }

                        LazyVStack(spacing: 2) {
                            ForEach(Array(tracks.enumerated()), id: \.element.key) { idx, track in
                                TrackRowView(track: track, index: idx) {
                                    state.playTracks(tracks, startAt: idx)
                                }
                            }
                        }

                        if state.hasMoreSearchResults {
                            HStack(spacing: GlassSpacing.s3) {
                                Spacer()
                                if state.isLoadingMoreSearch {
                                    GlassSpinner(size: 14)
                                    Text("正在加载更多…")
                                        .font(GlassTypography.caption)
                                        .foregroundStyle(theme.colors.textSecondary)
                                } else {
                                    Button("加载更多") {
                                        state.loadMoreSearchResults()
                                    }
                                    .glassButtonStyle()
                                }
                                Spacer()
                            }
                            .padding(.vertical, GlassSpacing.s3)
                        }
                    }
                }
            }
        }
    }
}
