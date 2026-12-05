import AppKit
import Darwin
import SwiftUI

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    private let popover = NSPopover()
    private var statusItem: NSStatusItem!
    private var hosting: NSHostingController<RootView>!
    private var model: ServerModel!
    private var signalSources: [DispatchSourceSignal] = []

    func applicationDidFinishLaunching(_ notification: Notification) {
        installSignalHandlers()

        model = ServerModel()
        hosting = NSHostingController(rootView: RootView(model: model))
        popover.contentViewController = hosting
        popover.contentSize = NSSize(width: 460, height: 760)
        popover.behavior = .semitransient
        popover.animates = true

        statusItem = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
        if let button = statusItem.button {
            let image = NSImage(systemSymbolName: "house.fill", accessibilityDescription: "米家")
            image?.isTemplate = true
            button.image = image
            button.toolTip = "米家控制台"
            button.action = #selector(togglePopover(_:))
            button.target = self
        }

        Task {
            await model.bootstrap()
            let show = ProcessInfo.processInfo.environment["MIJIA_MENUBAR_SHOW"]
            let forceShow = show == "1"
            let suppress = show == "0" || show == "false"
            let defaults = UserDefaults.standard
            if !suppress && (forceShow || !defaults.bool(forKey: "didShowMenuBarIntro")) {
                defaults.set(true, forKey: "didShowMenuBarIntro")
                try? await Task.sleep(nanoseconds: 500_000_000)
                showPopover()
            }
        }
    }

    func applicationWillTerminate(_ notification: Notification) {
        // The core lives in-process; the OS reclaims it with the app. Nothing
        // to stop here — no child process and no listening port.
    }

    @objc private func togglePopover(_ sender: Any?) {
        if popover.isShown {
            popover.performClose(sender)
        } else {
            showPopover()
        }
    }

    private func showPopover() {
        guard let button = statusItem.button else { return }
        NSApp.activate(ignoringOtherApps: true)
        popover.show(relativeTo: button.bounds, of: button, preferredEdge: .minY)
        popover.contentViewController?.view.window?.makeKey()
        Task { await model.refresh() }
    }

    private func installSignalHandlers() {
        for sig in [SIGTERM, SIGINT] {
            signal(sig, SIG_IGN)
            let source = DispatchSource.makeSignalSource(signal: sig, queue: .main)
            source.setEventHandler {
                NSApp.terminate(nil)
            }
            source.resume()
            signalSources.append(source)
        }
    }
}
