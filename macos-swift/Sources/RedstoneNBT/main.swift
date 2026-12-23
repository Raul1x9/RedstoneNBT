import AppKit
import Darwin

final class AppDelegate: NSObject, NSApplicationDelegate {
    private var mainController: MainWindowController?
    private var pendingOpenPaths: [String] = []
    private var benchmarkStartup: Bool = false
    private let bootStart = CFAbsoluteTimeGetCurrent()

    func applicationDidFinishLaunching(_ notification: Notification) {
        let controller = MainWindowController()
        self.mainController = controller

        let args = CommandLine.arguments.dropFirst()
        for arg in args {
            if arg == "--benchmark-startup" {
                benchmarkStartup = true
                continue
            }
            if arg.hasPrefix("-psn_") {
                continue // macOS LaunchServices process serial number arg
            }
            pendingOpenPaths.append(arg)
        }

        for path in pendingOpenPaths {
            controller.openPath(path)
        }
        pendingOpenPaths.removeAll()

        controller.showWindow(nil)
        NSApp.activate(ignoringOtherApps: true)

        if benchmarkStartup {
            DispatchQueue.main.async { [weak self] in
                guard let self = self else { return }
                let ms = (CFAbsoluteTimeGetCurrent() - self.bootStart) * 1000.0
                var info = mach_task_basic_info()
                var count = mach_msg_type_number_t(MemoryLayout<mach_task_basic_info>.size) / 4
                let kerr = withUnsafeMutablePointer(to: &info) {
                    $0.withMemoryRebound(to: integer_t.self, capacity: Int(count)) {
                        task_info(mach_task_self_, task_flavor_t(MACH_TASK_BASIC_INFO), $0, &count)
                    }
                }
                let rssKb = (kerr == KERN_SUCCESS) ? (info.resident_size / 1024) : 0
                print(String(format: "MACOS_SWIFT_BENCH: first_frame_ms=%.2f rss_kb=%llu", ms, rssKb))
                NSApp.terminate(nil)
            }
        }
    }

    func application(_ application: NSApplication, open urls: [URL]) {
        for url in urls {
            if let controller = mainController {
                controller.openPath(url.path)
            } else {
                pendingOpenPaths.append(url.path)
            }
        }
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        return true
    }

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        if let controller = mainController, !controller.confirmCloseIfUnsaved() {
            return .terminateCancel
        }
        return .terminateNow
    }
}

let app = NSApplication.shared
app.setActivationPolicy(.regular)
let delegate = AppDelegate()
app.delegate = delegate
app.run()
