import AppKit
import AVFoundation
import CoreAudio
import Foundation
import MediaPlayer

/// Native macOS audio player backed by AVPlayer + MediaPlayer (Control Center / Media Keys)
/// + CoreAudio default output device disconnect listener (auto-pause when headphones disconnect).
@MainActor
final class AudioPlayerService {
    private var player: AVPlayer?
    private var timeObserver: Any?
    private var endObserver: Any?
    private var statusObserver: NSKeyValueObservation?
    private var volume: Float = 0.8
    private var muted: Bool = false

    var onTimeUpdate: ((UInt64, UInt64) -> Void)?
    var onPlayingChanged: ((Bool) -> Void)?
    var onEnded: (() -> Void)?
    var onError: ((String) -> Void)?
    var onRemoteCommand: ((String, UInt64) -> Void)?

    private var lastOutputDeviceId: AudioDeviceID = 0

    init() {
        setupRemoteCommands()
        setupOutputDeviceWatch()
    }

    func loadAndPlay(urlString: String, title: String, artist: String, album: String, coverUrl: String?, durationMs: UInt64) {
        cleanupCurrentItem()
        guard let url = urlString.hasPrefix("/") ? URL(fileURLWithPath: urlString) : URL(string: urlString) else {
            onError?("无效播放地址")
            return
        }

        let item = AVPlayerItem(url: url)
        let p = player ?? AVPlayer()
        player = p
        p.volume = muted ? 0 : volume
        p.replaceCurrentItem(with: item)

        statusObserver = item.observe(\.status, options: [.new]) { [weak self] it, _ in
            Task { @MainActor in
                if it.status == .failed {
                    self?.onError?(it.error?.localizedDescription ?? "音频加载失败")
                }
            }
        }

        endObserver = NotificationCenter.default.addObserver(
            forName: .AVPlayerItemDidPlayToEndTime,
            object: item,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor in
                self?.onEnded?()
            }
        }

        let interval = CMTime(seconds: 0.25, preferredTimescale: CMTimeScale(NSEC_PER_SEC))
        timeObserver = p.addPeriodicTimeObserver(forInterval: interval, queue: .main) { [weak self] cmTime in
            Task { @MainActor in
                guard let self, let curItem = self.player?.currentItem else { return }
                let curMs = UInt64(max(0, cmTime.seconds * 1000.0))
                let durSec = curItem.duration.seconds
                let durMs = durSec.isFinite && durSec > 0 ? UInt64(durSec * 1000.0) : durationMs
                self.onTimeUpdate?(curMs, durMs)
                self.updateNowPlayingProgress(elapsedSec: cmTime.seconds, durationSec: Double(durMs) / 1000.0, rate: self.player?.rate ?? 0)
            }
        }

        updateNowPlayingMetadata(title: title, artist: artist, album: album, coverUrl: coverUrl, durationMs: durationMs)
        p.play()
        onPlayingChanged?(true)
    }

    func play() {
        player?.play()
        onPlayingChanged?(true)
    }

    func pause() {
        player?.pause()
        onPlayingChanged?(false)
    }

    func stop() {
        cleanupCurrentItem()
        player?.replaceCurrentItem(with: nil)
        MPNowPlayingInfoCenter.default().nowPlayingInfo = nil
        onPlayingChanged?(false)
    }

    func seek(ms: UInt64) {
        let target = CMTime(seconds: Double(ms) / 1000.0, preferredTimescale: CMTimeScale(NSEC_PER_SEC))
        player?.seek(to: target, toleranceBefore: .zero, toleranceAfter: .zero)
    }

    func setVolume(_ vol: Double) {
        volume = Float(max(0, min(1, vol)))
        if !muted { player?.volume = volume }
    }

    func setMuted(_ m: Bool) {
        muted = m
        player?.volume = m ? 0 : volume
    }

    private func cleanupCurrentItem() {
        if let obs = timeObserver, let p = player {
            p.removeTimeObserver(obs)
        }
        timeObserver = nil
        if let end = endObserver {
            NotificationCenter.default.removeObserver(end)
        }
        endObserver = nil
        statusObserver?.invalidate()
        statusObserver = nil
    }

    // MARK: - macOS MediaPlayer / Control Center

    private func setupRemoteCommands() {
        let center = MPRemoteCommandCenter.shared()
        center.playCommand.addTarget { [weak self] _ in
            Task { @MainActor in self?.onRemoteCommand?("play", 0) }
            return .success
        }
        center.pauseCommand.addTarget { [weak self] _ in
            Task { @MainActor in self?.onRemoteCommand?("pause", 0) }
            return .success
        }
        center.togglePlayPauseCommand.addTarget { [weak self] _ in
            Task { @MainActor in self?.onRemoteCommand?("toggle", 0) }
            return .success
        }
        center.nextTrackCommand.addTarget { [weak self] _ in
            Task { @MainActor in self?.onRemoteCommand?("next", 0) }
            return .success
        }
        center.previousTrackCommand.addTarget { [weak self] _ in
            Task { @MainActor in self?.onRemoteCommand?("prev", 0) }
            return .success
        }
        center.changePlaybackPositionCommand.addTarget { [weak self] ev in
            guard let posEv = ev as? MPChangePlaybackPositionCommandEvent else { return .commandFailed }
            let ms = UInt64(max(0, posEv.positionTime * 1000.0))
            Task { @MainActor in self?.onRemoteCommand?("seek", ms) }
            return .success
        }
    }

    private func updateNowPlayingMetadata(title: String, artist: String, album: String, coverUrl: String?, durationMs: UInt64) {
        var info: [String: Any] = [
            MPMediaItemPropertyTitle: title,
            MPMediaItemPropertyArtist: artist,
            MPMediaItemPropertyAlbumTitle: album,
            MPMediaItemPropertyPlaybackDuration: Double(durationMs) / 1000.0,
            MPNowPlayingInfoPropertyElapsedPlaybackTime: 0.0,
            MPNowPlayingInfoPropertyPlaybackRate: 1.0,
        ]
        MPNowPlayingInfoCenter.default().nowPlayingInfo = info

        if let coverUrl, let url = URL(string: coverUrl) {
            Task.detached {
                if let (data, _) = try? await MusicHTTP.session.data(from: url),
                   let img = NSImage(data: data) {
                    let size = img.size
                    let artwork = MPMediaItemArtwork(boundsSize: size) { _ in
                        NSImage(data: data) ?? NSImage(size: size)
                    }
                    await MainActor.run {
                        var current = MPNowPlayingInfoCenter.default().nowPlayingInfo ?? info
                        current[MPMediaItemPropertyArtwork] = artwork
                        MPNowPlayingInfoCenter.default().nowPlayingInfo = current
                    }
                }
            }
        }
    }

    private func updateNowPlayingProgress(elapsedSec: Double, durationSec: Double, rate: Float) {
        guard var info = MPNowPlayingInfoCenter.default().nowPlayingInfo else { return }
        info[MPNowPlayingInfoPropertyElapsedPlaybackTime] = elapsedSec
        if durationSec > 0 { info[MPMediaItemPropertyPlaybackDuration] = durationSec }
        info[MPNowPlayingInfoPropertyPlaybackRate] = rate
        MPNowPlayingInfoCenter.default().nowPlayingInfo = info
    }

    // MARK: - CoreAudio Output Device Disconnect Auto-Pause

    private func setupOutputDeviceWatch() {
        lastOutputDeviceId = currentDefaultOutputDevice()
        var addr = AudioObjectPropertyAddress(
            mSelector: kAudioHardwarePropertyDefaultOutputDevice,
            mScope: kAudioObjectPropertyScopeGlobal,
            mElement: kAudioObjectPropertyElementMain
        )
        let ref = Unmanaged.passUnretained(self).toOpaque()
        AudioObjectAddPropertyListener(AudioObjectID(kAudioObjectSystemObject), &addr, { _, _, _, clientData in
            guard let clientData else { return noErr }
            let me = Unmanaged<AudioPlayerService>.fromOpaque(clientData).takeUnretainedValue()
            Task { @MainActor in me.handleOutputDeviceChanged() }
            return noErr
        }, ref)
    }

    private func handleOutputDeviceChanged() {
        let current = currentDefaultOutputDevice()
        if lastOutputDeviceId != 0 && current != lastOutputDeviceId && !isDeviceAlive(lastOutputDeviceId) {
            pause()
        }
        lastOutputDeviceId = current
    }

    private func currentDefaultOutputDevice() -> AudioDeviceID {
        var devId: AudioDeviceID = 0
        var size = UInt32(MemoryLayout<AudioDeviceID>.size)
        var addr = AudioObjectPropertyAddress(
            mSelector: kAudioHardwarePropertyDefaultOutputDevice,
            mScope: kAudioObjectPropertyScopeGlobal,
            mElement: kAudioObjectPropertyElementMain
        )
        AudioObjectGetPropertyData(AudioObjectID(kAudioObjectSystemObject), &addr, 0, nil, &size, &devId)
        return devId
    }

    private func isDeviceAlive(_ devId: AudioDeviceID) -> Bool {
        var alive: UInt32 = 0
        var size = UInt32(MemoryLayout<UInt32>.size)
        var addr = AudioObjectPropertyAddress(
            mSelector: kAudioDevicePropertyDeviceIsAlive,
            mScope: kAudioObjectPropertyScopeGlobal,
            mElement: kAudioObjectPropertyElementMain
        )
        let status = AudioObjectGetPropertyData(devId, &addr, 0, nil, &size, &alive)
        return status == noErr && alive != 0
    }
}
