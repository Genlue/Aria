import AppKit
import SwiftUI

@main
struct AriaMacApp: App {
    @State private var appState = AriaAppState()

    var body: some Scene {
        WindowGroup("Aria") {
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
