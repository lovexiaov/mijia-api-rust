import AppKit

/// Entry point for the menubar shell.
///
/// This is an accessory app (`LSUIElement`), so there is no Dock icon or main
/// window: `AppDelegate` owns the status item and the popover.
@main
@MainActor
struct MijiaMenuBarApp {
    static func main() {
        let app = NSApplication.shared
        let delegate = AppDelegate()
        app.delegate = delegate
        app.setActivationPolicy(.accessory)
        withExtendedLifetime(delegate) {
            app.run()
        }
    }
}
