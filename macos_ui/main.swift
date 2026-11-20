import Cocoa
import WebKit

class AppDelegate: NSObject, NSApplicationDelegate, WKUIDelegate, NSWindowDelegate {
    var window: NSWindow!
    var webView: WKWebView!
    var engineProcess: Process?
    let port: Int = 8787

    func applicationDidFinishLaunching(_ notification: Notification) {
        setupMenu()
        startRustEngine()

        let frame = NSRect(x: 0, y: 0, width: 1380, height: 880)
        window = NSWindow(
            contentRect: frame,
            styleMask: [.titled, .closable, .miniaturizable, .resizable],
            backing: .buffered,
            defer: false
        )
        window.title = "NALA-CreatorOS-Studio · Native Rust Cinema Workstation"
        window.center()
        window.backgroundColor = NSColor(calibratedRed: 0.03, green: 0.04, blue: 0.05, alpha: 1.0)
        window.delegate = self

        let cfg = WKWebViewConfiguration()
        cfg.preferences.setValue(true, forKey: "developerExtrasEnabled")
        webView = WKWebView(frame: frame, configuration: cfg)
        webView.uiDelegate = self
        webView.autoresizingMask = [.width, .height]
        window.contentView = webView
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)

        waitForEngineAndLoad(attempts: 40)
    }

    func setupMenu() {
        let mainMenu = NSMenu()
        let appMenuItem = NSMenuItem()
        mainMenu.addItem(appMenuItem)
        let appMenu = NSMenu()
        appMenu.addItem(withTitle: "Reload Studio", action: #selector(reloadPage), keyEquivalent: "r")
        appMenu.addItem(NSMenuItem.separator())
        appMenu.addItem(withTitle: "Quit NALA-CreatorOS-Studio", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        appMenuItem.submenu = appMenu

        let editMenuItem = NSMenuItem()
        mainMenu.addItem(editMenuItem)
        let editMenu = NSMenu(title: "Edit")
        editMenu.addItem(withTitle: "Cut", action: #selector(NSText.cut(_:)), keyEquivalent: "x")
        editMenu.addItem(withTitle: "Copy", action: #selector(NSText.copy(_:)), keyEquivalent: "c")
        editMenu.addItem(withTitle: "Paste", action: #selector(NSText.paste(_:)), keyEquivalent: "v")
        editMenu.addItem(withTitle: "Select All", action: #selector(NSText.selectAll(_:)), keyEquivalent: "a")
        editMenuItem.submenu = editMenu

        NSApp.mainMenu = mainMenu
    }

    @objc func reloadPage() {
        webView?.reload()
    }

    func startRustEngine() {
        guard let macOSDir = Bundle.main.executableURL?.deletingLastPathComponent() else { return }
        let engineURL = macOSDir.appendingPathComponent("nala-creatoros-engine")
        guard FileManager.default.isExecutableFile(atPath: engineURL.path) else { return }

        let proc = Process()
        proc.executableURL = engineURL
        proc.arguments = ["--headless"]
        var env = ProcessInfo.processInfo.environment
        env["NALA_CREATOROS_PORT"] = String(port)
        env["NALA_CREATOROS_BIND"] = "127.0.0.1"
        if let resDir = Bundle.main.resourceURL {
            env["CREATOROS_WORKFLOWS_DIR"] = resDir.appendingPathComponent("workflows").path
            let extraBin = resDir.appendingPathComponent("bin").path
            env["PATH"] = "\(extraBin):/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin"
        }
        proc.environment = env
        do {
            try proc.run()
            self.engineProcess = proc
        } catch {
            NSLog("Failed to launch nala-creatoros-engine: \(error)")
        }
    }

    func waitForEngineAndLoad(attempts: Int) {
        let healthURL = URL(string: "http://127.0.0.1:\(port)/api/health")!
        let task = URLSession.shared.dataTask(with: healthURL) { _, response, _ in
            if let http = response as? HTTPURLResponse, http.statusCode == 200 {
                DispatchQueue.main.async {
                    let appURL = URL(string: "http://127.0.0.1:\(self.port)/")!
                    self.webView.load(URLRequest(url: appURL))
                }
            } else if attempts > 0 {
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.1) {
                    self.waitForEngineAndLoad(attempts: attempts - 1)
                }
            }
        }
        task.resume()
    }

    func webView(
        _ webView: WKWebView,
        runOpenPanelWith parameters: WKOpenPanelParameters,
        initiatedByFrame frame: WKFrameInfo,
        completionHandler: @escaping ([URL]?) -> Void
    ) {
        let panel = NSOpenPanel()
        panel.allowsMultipleSelection = parameters.allowsMultipleSelection
        panel.canChooseFiles = true
        panel.canChooseDirectories = false
        panel.begin { resp in
            completionHandler(resp == .OK ? panel.urls : nil)
        }
    }

    func applicationWillTerminate(_ notification: Notification) {
        engineProcess?.terminate()
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        return true
    }
}

let app = NSApplication.shared
app.setActivationPolicy(.regular)
let delegate = AppDelegate()
app.delegate = delegate
app.run()
