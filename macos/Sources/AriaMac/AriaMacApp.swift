import AppKit
import SwiftUI

final class AriaMacAppDelegate: NSObject, NSApplicationDelegate {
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
}

@main
struct AriaMacApp: App {
    @NSApplicationDelegateAdaptor(AriaMacAppDelegate.self) private var appDelegate
    @State private var appState = AriaAppState()

    var body: some Scene {
        Window("Aria", id: "main") {
            MainWindowView()
                .environment(appState)
                .tint(appState.accentSwiftColor)
                .preferredColorScheme(colorScheme)
                .frame(minWidth: 960, minHeight: 640)
                .onAppear {
                    NSApp.setActivationPolicy(.regular)
                }
        }
        .windowStyle(.hiddenTitleBar)
        .defaultSize(width: 1200, height: 800)
        .commands {
            CommandGroup(after: .appInfo) {
                Button("播放 / 暂停") { appState.togglePlay() }
                    .keyboardShortcut(.space, modifiers: [])
                Button("上一首") { appState.playPrev() }
                    .keyboardShortcut(.leftArrow, modifiers: .command)
                Button("下一首") { appState.playNext() }
                    .keyboardShortcut(.rightArrow, modifiers: .command)
            }
        }
    }

    private var colorScheme: ColorScheme? {
        switch appState.settings.themeMode.lowercased() {
        case "light": return .light
        case "dark": return .dark
        default: return nil
        }
    }
}
