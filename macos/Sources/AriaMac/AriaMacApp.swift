import AppKit
import GlassCore
import GlassDesign
import SwiftUI

@MainActor
final class AriaMacAppDelegate: NSObject, NSApplicationDelegate {
    weak var appState: AriaAppState?
    private var keyMonitor: Any?

    func applicationDidFinishLaunching(_ notification: Notification) {
        if let bundleId = Bundle.main.bundleIdentifier {
            let curPid = ProcessInfo.processInfo.processIdentifier
            let others = NSRunningApplication.runningApplications(withBundleIdentifier: bundleId)
                .filter { $0.processIdentifier != curPid }
            if let existing = others.first {
                existing.activate(options: [.activateAllWindows])
                NSApp.terminate(nil)
                return
            }
        }
        installKeyMonitor()
    }

    func applicationWillTerminate(_ notification: Notification) {
        appState?.prepareForTermination()
        if let keyMonitor {
            NSEvent.removeMonitor(keyMonitor)
            self.keyMonitor = nil
        }
    }

    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
        if !flag {
            for win in sender.windows {
                win.makeKeyAndOrderFront(nil)
            }
        }
        sender.activate(ignoringOtherApps: true)
        return true
    }

    private func installKeyMonitor() {
        guard keyMonitor == nil else { return }
        keyMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] event in
            let keyCode = event.keyCode
            let hasModifiers = !event.modifierFlags.intersection([.command, .option, .control, .shift]).isEmpty
            let shouldConsume = MainActor.assumeIsolated {
                guard let self, let state = self.appState else { return false }
                if NSApp.keyWindow?.firstResponder is NSTextView {
                    return false
                }
                guard !hasModifiers else { return false }

                switch keyCode {
                case 49: // Space
                    state.togglePlay()
                    return true
                case 53: // Escape
                    if state.nowPlayingOpen {
                        state.nowPlayingOpen = false
                        return true
                    }
                    return false
                case 123: // Left arrow (-5s)
                    guard state.currentTrack != nil else { return false }
                    let target = state.currentMs > 5000 ? state.currentMs - 5000 : 0
                    state.seek(ms: target)
                    return true
                case 124: // Right arrow (+5s)
                    guard state.currentTrack != nil else { return false }
                    let maxMs = state.durationMs
                    let target = maxMs > 0 ? min(maxMs, state.currentMs + 5000) : state.currentMs + 5000
                    state.seek(ms: target)
                    return true
                default:
                    return false
                }
            }
            return shouldConsume ? nil : event
        }
    }
}

@main
struct AriaMacApp: App {
    @NSApplicationDelegateAdaptor(AriaMacAppDelegate.self) private var appDelegate
    @State private var appState = AriaAppState()
    @State private var glassTheme = GlassTheme(themeMode: .system, locale: .zhCn)

    var body: some Scene {
        Window("Aria", id: "main") {
            MainWindowView()
                .environment(appState)
                .glassThemeRoot(theme: glassTheme)
                .frame(minWidth: 960, minHeight: 640)
                .onAppear {
                    NSApp.setActivationPolicy(.regular)
                    appDelegate.appState = appState
                    syncGlassTheme()
                    applyAppearance()
                }
                .onChange(of: appState.settings.themeMode) { _, _ in
                    syncGlassTheme()
                    applyAppearance()
                }
                .onChange(of: appState.settings.accentColor) { _, _ in
                    syncGlassTheme()
                }
        }
        .windowToolbarStyle(.unified)
        .defaultSize(width: 1200, height: 800)
        .commands {
            CommandMenu("播放") {
                Button(appState.isPlaying ? "暂停" : "播放") {
                    appState.togglePlay()
                }
                .keyboardShortcut("p", modifiers: .command)

                Button("上一首") {
                    appState.playPrev()
                }
                .keyboardShortcut(.leftArrow, modifiers: .command)

                Button("下一首") {
                    appState.playNext()
                }
                .keyboardShortcut(.rightArrow, modifiers: .command)

                Divider()

                Button("增大音量") {
                    appState.adjustVolume(delta: 0.05)
                }
                .keyboardShortcut(.upArrow, modifiers: .command)

                Button("减小音量") {
                    appState.adjustVolume(delta: -0.05)
                }
                .keyboardShortcut(.downArrow, modifiers: .command)

                Button(appState.isMuted ? "取消静音" : "静音") {
                    appState.toggleMute()
                }
                .keyboardShortcut("m", modifiers: .command)

                Divider()

                Button(appState.nowPlayingOpen ? "收起播放页" : "打开播放页") {
                    if appState.nowPlayingOpen || appState.currentTrack != nil {
                        appState.nowPlayingOpen.toggle()
                    }
                }
                .keyboardShortcut("l", modifiers: .command)
            }
        }

        Settings {
            SettingsView()
                .environment(appState)
                .glassThemeRoot(theme: glassTheme)
                .frame(minWidth: 620, minHeight: 540)
                .onAppear {
                    syncGlassTheme()
                    applyAppearance()
                }
        }

        MenuBarExtra(
            isInserted: Binding(
                get: { appState.settings.showMenuBarIcon },
                set: { newValue in
                    var next = appState.settings
                    next.showMenuBarIcon = newValue
                    appState.saveSettings(next)
                }
            )
        ) {
            MenuBarExtraView()
                .environment(appState)
                .glassThemeRoot(theme: glassTheme)
        } label: {
            MenuBarLabelView()
                .environment(appState)
        }
        .menuBarExtraStyle(.window)
    }

    private func syncGlassTheme() {
        switch appState.settings.themeMode.lowercased() {
        case "light": glassTheme.themeMode = .light
        case "dark": glassTheme.themeMode = .dark
        default: glassTheme.themeMode = .system
        }
        glassTheme.setAccentHex(Self.accentHex(for: appState.settings.accentColor))
    }

    private static func accentHex(for key: String) -> String {
        switch key.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() {
        case "blue": return "#0a84ff"
        case "pink", "rose": return "#ff2d55"
        case "red": return "#ff453a"
        case "orange", "amber": return "#ff9f0a"
        case "yellow": return "#ffd60a"
        case "green": return "#30d158"
        case "teal", "cyan": return "#32ade6"
        case "purple": return "#bf5af2"
        case "graphite": return "#8e8e93"
        case "indigo": return "#5e5ce6"
        default:
            return key.hasPrefix("#") ? key : "#5e5ce6"
        }
    }

    private func applyAppearance() {
        let target: NSAppearance?
        switch appState.settings.themeMode.lowercased() {
        case "light":
            target = NSAppearance(named: .aqua)
        case "dark":
            target = NSAppearance(named: .darkAqua)
        default:
            target = nil
        }
        NSApp.appearance = target
        for window in NSApp.windows {
            window.appearance = target
        }
    }
}
