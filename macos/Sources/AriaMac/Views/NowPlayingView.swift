import SwiftUI

struct NowPlayingView: View {
    @Environment(AriaAppState.self) private var state
    @State private var vinylAngle: Double = 0

    var body: some View {
        ZStack {
            ambientBackground

            VStack(spacing: 0) {
                // Top bar
                HStack {
                    Button {
                        state.nowPlayingOpen = false
                    } label: {
                        Image(systemName: "chevron.down")
                            .font(.title2.weight(.semibold))
                            .padding(8)
                    }
                    .buttonStyle(.borderless)

                    Spacer()

                    Button {
                        var s = state.settings
                        s.npCoverMode = s.npCoverMode == "vinyl" ? "square" : "vinyl"
                        state.saveSettings(s)
                    } label: {
                        Label(state.settings.npCoverMode == "vinyl" ? "方形封面" : "黑胶模式", systemImage: "record.circle")
                    }
                    .buttonStyle(.bordered)
                }
                .padding(.horizontal, 28)
                .padding(.top, 20)

                HStack(spacing: 48) {
                    // Left: Artwork + Controls
                    VStack(spacing: 24) {
                        Spacer()
                        artworkView
                        VStack(spacing: 6) {
                            Text(state.currentTrack?.name ?? "")
                                .font(.title.bold())
                                .lineLimit(1)
                            Text(state.currentTrack?.artist ?? "")
                                .font(.title3)
                                .foregroundStyle(.secondary)
                                .lineLimit(1)
                        }

                        // Progress Slider
                        VStack(spacing: 6) {
                            Slider(
                                value: Binding(get: { Double(state.currentMs) }, set: { state.seek(ms: UInt64($0)) }),
                                in: 0...Double(max(state.durationMs, 1))
                            )
                            HStack {
                                Text(AriaFormatting.formatDuration(state.currentMs))
                                Spacer()
                                Text(AriaFormatting.formatDuration(state.durationMs))
                            }
                            .font(.caption.monospacedDigit())
                            .foregroundStyle(.secondary)
                        }
                        .frame(maxWidth: 360)

                        HStack(spacing: 28) {
                            Button { state.cyclePlayMode() } label: {
                                Image(systemName: state.playMode.systemImage).font(.title3)
                            }.buttonStyle(.borderless)

                            Button { state.playPrev() } label: {
                                Image(systemName: "backward.fill").font(.title)
                            }.buttonStyle(.borderless)

                            Button { state.togglePlay() } label: {
                                Image(systemName: state.isPlaying ? "pause.circle.fill" : "play.circle.fill")
                                    .font(.system(size: 56))
                            }.buttonStyle(.borderless)

                            Button { state.playNext() } label: {
                                Image(systemName: "forward.fill").font(.title)
                            }.buttonStyle(.borderless)

                            if let track = state.currentTrack {
                                Button { state.toggleFavorite(track) } label: {
                                    Image(systemName: state.isFavorite(track) ? "heart.fill" : "heart")
                                        .font(.title3)
                                        .foregroundStyle(state.isFavorite(track) ? .red : .primary)
                                }.buttonStyle(.borderless)
                            }
                        }
                        Spacer()
                    }
                    .frame(maxWidth: 420)

                    // Right: Synced Lyrics
                    lyricsPanel
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                }
                .padding(.horizontal, 48)
                .padding(.bottom, 32)
            }
        }
        .foregroundStyle(.white)
    }

    @ViewBuilder
    private var ambientBackground: some View {
        ZStack {
            Color.black
            if let urlStr = state.currentTrack?.coverUrl, let u = URL(string: urlStr) {
                AsyncImage(url: u) { phase in
                    if case .success(let img) = phase {
                        img.resizable()
                            .scaledToFill()
                            .blur(radius: 72)
                            .scaleEffect(1.25)
                            .opacity(0.55)
                    }
                }
            }
            LinearGradient(
                colors: [state.accentSwiftColor.opacity(0.28), .black.opacity(0.65)],
                startPoint: .topLeading,
                endPoint: .bottomTrailing
            )
        }
        .ignoresSafeArea()
    }

    @ViewBuilder
    private var artworkView: some View {
        if state.settings.npCoverMode == "vinyl" {
            ZStack {
                Circle()
                    .fill(RadialGradient(colors: [.black, Color(white: 0.14), .black], center: .center, startRadius: 30, endRadius: 165))
                    .frame(width: 310, height: 310)
                    .shadow(color: .black.opacity(0.5), radius: 24, y: 12)
                CoverArtView(url: state.currentTrack?.coverUrl, size: 196, cornerRadius: 98)
            }
            .rotationEffect(.degrees(vinylAngle))
            .onReceive(Timer.publish(every: 0.03, on: .main, in: .common).autoconnect()) { _ in
                if state.isPlaying { vinylAngle = (vinylAngle + 0.35).truncatingRemainder(dividingBy: 360) }
            }
        } else {
            CoverArtView(url: state.currentTrack?.coverUrl, size: 300, cornerRadius: 20)
                .shadow(color: .black.opacity(0.45), radius: 28, y: 14)
        }
    }

    private var lyricsPanel: some View {
        ScrollViewReader { proxy in
            ScrollView(showsIndicators: false) {
                if state.lyrics.isEmpty {
                    Text("暂无歌词")
                        .font(.title2)
                        .foregroundStyle(.secondary)
                        .padding(.top, 140)
                } else {
                    LazyVStack(alignment: .leading, spacing: state.settings.lyricLineGap) {
                        Spacer().frame(height: 120)
                        ForEach(Array(state.lyrics.enumerated()), id: \.offset) { idx, line in
                            let isActive = state.activeLyricIndex == idx
                            VStack(alignment: .leading, spacing: 4) {
                                Text(line.text)
                                    .font(.system(size: state.settings.lyricFontSize, weight: isActive ? .bold : .medium))
                                    .foregroundStyle(isActive ? .white : .white.opacity(0.42))
                                    .scaleEffect(isActive ? 1.03 : 1.0, anchor: .leading)
                                if state.settings.showTranslation, let trans = line.translation, !trans.isEmpty {
                                    Text(trans)
                                        .font(.system(size: max(14, state.settings.lyricFontSize * 0.62)))
                                        .foregroundStyle(isActive ? .white.opacity(0.85) : .white.opacity(0.32))
                                }
                            }
                            .id(idx)
                            .contentShape(Rectangle())
                            .onTapGesture { state.seek(ms: line.timeMs) }
                            .animation(.easeOut(duration: 0.22), value: state.activeLyricIndex)
                        }
                        Spacer().frame(height: 160)
                    }
                    .padding(.horizontal, 16)
                }
            }
            .onChange(of: state.activeLyricIndex) { _, newIdx in
                if let newIdx {
                    withAnimation(.easeInOut(duration: 0.35)) {
                        proxy.scrollTo(newIdx, anchor: .center)
                    }
                }
            }
        }
    }
}
