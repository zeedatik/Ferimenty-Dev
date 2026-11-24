import AppKit
import Darwin
import Foundation
import WebKit

struct LaunchError: LocalizedError {
    let message: String
    var errorDescription: String? { message }
}

struct Options {
    var profile = "dev-mac"
    var data: URL?
    var noBrowser = false
    var check = false

    init(_ arguments: [String]) throws {
        var options = arguments.makeIterator()
        while let option = options.next() {
            switch option {
            case "--profile":
                guard let value = options.next(), ["dev-mac", "media", "fake"].contains(value) else {
                    throw LaunchError(message: "Usa --profile dev-mac, media o fake.")
                }
                profile = value
            case "--data-dir":
                guard let value = options.next(), !value.hasPrefix("--"), !value.isEmpty else {
                    throw LaunchError(message: "--data-dir necesita una ruta.")
                }
                data = URL(fileURLWithPath: value, isDirectory: true)
            case "--no-browser", "--no-window":
                noBrowser = true
            case "--check":
                check = true
            case let value where value.hasPrefix("-psn_"):
                continue
            default:
                throw LaunchError(message: "Opción desconocida: \(option)")
            }
        }
    }
}

struct Runtime {
    let resources: URL
    let options: Options
    let data: URL
    let environment: [String: String]
    var binary: URL { resources.appendingPathComponent("ferimenty") }
    var front: URL { resources.appendingPathComponent("front", isDirectory: true) }
    var log: URL { data.appendingPathComponent("launcher.log") }

    init(_ options: Options) throws {
        guard let resources = Bundle.main.resourceURL else {
            throw LaunchError(message: "No se encontraron los recursos de Ferimenty.app.")
        }
        self.resources = resources
        self.options = options
        let applicationSupport = try FileManager.default.url(
            for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: false
        )
        data = options.data ?? applicationSupport.appendingPathComponent("Ferimenty", isDirectory: true)

        var env = ProcessInfo.processInfo.environment
        let search = ["/opt/homebrew/opt/ffmpeg-full/bin", "/opt/homebrew/bin",
                      "/usr/local/bin", "/usr/bin", "/bin"]
        env["PATH"] = (search + [env["PATH"] ?? ""]).joined(separator: ":")
        let installed: [String?] = [env["FERIMENTY_CHROMIUM"],
                         "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
                         "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
                         "/Applications/Chromium.app/Contents/MacOS/Chromium",
                         FileManager.default.homeDirectoryForCurrentUser
                            .appendingPathComponent("Applications/Brave Browser.app/Contents/MacOS/Brave Browser").path,
                         FileManager.default.homeDirectoryForCurrentUser
                            .appendingPathComponent("Applications/Google Chrome.app/Contents/MacOS/Google Chrome").path]
        if let browser = installed.compactMap({ $0 }).first(where: FileManager.default.isExecutableFile(atPath:)) {
            env["FERIMENTY_CHROMIUM"] = browser
        }
        environment = env
    }

    func command(_ executable: String, _ args: [String]) -> (ok: Bool, data: Data) {
        let process = Process()
        let output = Pipe()
        process.executableURL = URL(fileURLWithPath: executable)
        process.arguments = args
        process.environment = environment
        process.standardOutput = output
        process.standardError = FileHandle.nullDevice
        do {
            try process.run()
            let data = output.fileHandleForReading.readDataToEndOfFile()
            process.waitUntilExit()
            return (process.terminationStatus == 0, data)
        } catch {
            return (false, Data())
        }
    }

    func prerequisites() -> [String] {
        let fs = FileManager.default
        var missing: [String] = []
        if !fs.isExecutableFile(atPath: binary.path)
            || !fs.fileExists(atPath: front.appendingPathComponent("index.html").path) {
            missing.append("Ferimenty.app está incompleta. Vuelve a construir el paquete.")
        }
        guard options.profile != "fake" else { return missing }
        if !fs.isExecutableFile(atPath: environment["FERIMENTY_CHROMIUM"] ?? "") {
            missing.append("Instala Brave, Chrome o Chromium para capturar las escenas.")
        }
        let filters = command("/usr/bin/env", ["ffmpeg", "-hide_banner", "-filters"])
        if !filters.ok || !String(decoding: filters.data, as: UTF8.self)
            .split(separator: "\n").contains(where: { $0.split(separator: " ").dropFirst().first == "subtitles" }) {
            missing.append("Hace falta ffmpeg con libass. En Homebrew el paquete es ffmpeg-full.")
        }
        if !command("/usr/bin/env", ["ffprobe", "-version"]).ok {
            missing.append("Hace falta ffprobe, incluido en ffmpeg-full.")
        }
        guard options.profile == "dev-mac" else { return missing }
        if !fs.isExecutableFile(atPath: "/usr/bin/say") || !fs.isExecutableFile(atPath: "/usr/bin/afconvert") {
            missing.append("La voz local usa say y afconvert de macOS.")
        }
        let response = command("/usr/bin/curl", ["-fsS", "--max-time", "3", "http://127.0.0.1:11434/api/tags"])
        let models = (try? JSONDecoder().decode(OllamaTags.self, from: response.data))?.models ?? []
        let writer = "qwen3:4b-instruct-2507-q4_K_M"
        if !response.ok {
            missing.append("Abre Ollama y verifica que responde en el puerto local 11434.")
        } else if !models.contains(where: { $0.name == writer }) {
            missing.append("Descarga el modelo con: ollama pull \(writer)")
        }
        return missing
    }
}

private struct OllamaTags: Decodable {
    struct Tag: Decodable { let name: String }
    let models: [Tag]
}

@MainActor
final class Launcher: NSObject, NSApplicationDelegate, NSWindowDelegate, WKNavigationDelegate, WKUIDelegate, WKDownloadDelegate {
    let runtime: Runtime
    private var child: Process?
    private var timer: Timer?
    private var signals: [DispatchSourceSignal] = []
    private var url: URL?
    private var logHandle: FileHandle?
    private var lock: Int32 = -1
    private var deadline = Date()
    private var window: NSWindow?
    private var webView: WKWebView?
    private var saved: [ObjectIdentifier: URL] = [:]

    init(_ runtime: Runtime) {
        self.runtime = runtime
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        installMenu()
        let problems = runtime.prerequisites()
        guard problems.isEmpty else {
            stopWithError("Revisa los requisitos para abrir Ferimenty.", detail: problems.joined(separator: "\n\n"))
            return
        }
        do {
            try start()
            if !runtime.options.noBrowser { showWindow() }
            timer = Timer.scheduledTimer(timeInterval: 0.25, target: self, selector: #selector(poll), userInfo: nil, repeats: true)
        } catch {
            stopWithError("No se inició Ferimenty.", detail: error.localizedDescription)
        }
    }

    private func start() throws {
        try FileManager.default.createDirectory(at: runtime.data, withIntermediateDirectories: true)
        let lockPath = runtime.data.appendingPathComponent("launcher.lock").path
        lock = Darwin.open(lockPath, O_CREAT | O_RDWR | O_CLOEXEC, 0o600)
        if lock < 0 || flock(lock, LOCK_EX | LOCK_NB) != 0 {
            throw LaunchError(message: "La carpeta de datos ya está en uso o no permite escritura.")
        }
        try Data().write(to: runtime.log, options: .atomic)
        let logHandle = try FileHandle(forWritingTo: runtime.log)
        self.logHandle = logHandle
        let process = Process()
        process.executableURL = runtime.binary
        process.currentDirectoryURL = runtime.resources
        process.arguments = ["serve", "--profile", runtime.options.profile, "--bind", "127.0.0.1:0",
                             "--data-dir", runtime.data.path, "--front-dir", runtime.front.path]
        process.environment = runtime.environment
        process.standardInput = FileHandle.nullDevice
        process.standardError = logHandle
        process.standardOutput = logHandle
        try process.run()
        child = process
        deadline = Date().addingTimeInterval(12)
        for number in [SIGINT, SIGTERM] {
            signal(number, SIG_IGN)
            let source = DispatchSource.makeSignalSource(signal: number, queue: .main)
            source.setEventHandler { NSApp.terminate(nil) }
            source.resume()
            signals.append(source)
        }
    }

    @objc private func poll() {
        if url != nil && child?.isRunning == true { return }
        let output = (try? String(contentsOf: runtime.log, encoding: .utf8)) ?? ""
        guard child?.isRunning == true else {
            stopWithError("El servidor de Ferimenty se cerró.", detail: output)
            return
        }
        guard url == nil else { return }
        let prefix = "Ferimenty disponible en "
        if let line = output.split(separator: "\n").first(where: { $0.hasPrefix(prefix) }),
           let ready = URL(string: String(line.dropFirst(prefix.count))),
           ready.scheme == "http", ready.host == "127.0.0.1", ready.port != nil {
            url = ready
            // Solo para el smoke y la consola: la ventana nunca muestra puerto ni URL.
            print("\(prefix)\(ready.absoluteString)")
            fflush(stdout)
            if !runtime.options.noBrowser { loadFront() }
        } else if Date() > deadline {
            stopWithError("El servidor tardó demasiado en iniciar.", detail: output)
        }
    }

    // MARK: Ventana

    /// WebKit añade esta marca al user-agent. El front la lee para mostrar la insignia «Local».
    private var userAgentTag: String {
        let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "0"
        return "FerimentyApp/\(version)"
    }

    /// Crea o recupera la ventana nativa. Tamaño y posición los recuerda el autosave de AppKit.
    private func showWindow() {
        if let window {
            window.makeKeyAndOrderFront(nil)
            NSApp.activate()
            return
        }
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 1180, height: 820),
                              styleMask: [.titled, .closable, .miniaturizable, .resizable],
                              backing: .buffered, defer: false)
        window.title = "Ferimenty"
        window.minSize = NSSize(width: 760, height: 560)
        window.isReleasedWhenClosed = false
        window.delegate = self
        if !window.setFrameUsingName("FerimentyMain") { window.center() }
        window.setFrameAutosaveName("FerimentyMain")
        let label = NSTextField(labelWithString: "Iniciando Ferimenty...")
        label.alignment = .center
        label.textColor = .secondaryLabelColor
        window.contentView = label
        self.window = window
        window.makeKeyAndOrderFront(nil)
        NSApp.activate()
        if url != nil { loadFront() }
    }

    private func loadFront() {
        guard let url, let window else { return }
        let view: WKWebView
        if let webView {
            view = webView
        } else {
            let configuration = WKWebViewConfiguration()
            configuration.applicationNameForUserAgent = userAgentTag
            view = WKWebView(frame: .zero, configuration: configuration)
            view.navigationDelegate = self
            view.uiDelegate = self
            webView = view
        }
        window.contentView = view
        window.makeFirstResponder(view)
        if view.url == nil { view.load(URLRequest(url: url)) }
    }

    private func isOwn(_ target: URL?) -> Bool {
        guard let target, let url else { return false }
        return target.scheme == url.scheme && target.host == url.host && target.port == url.port
    }

    private func openExternally(_ target: URL?) {
        guard let target, ["http", "https", "mailto"].contains(target.scheme?.lowercased() ?? "") else { return }
        NSWorkspace.shared.open(target)
    }

    // Lo propio se queda en la ventana. Los enlaces externos van al navegador de sistema.
    func webView(_ webView: WKWebView, decidePolicyFor navigationAction: WKNavigationAction,
                 decisionHandler: @escaping @MainActor @Sendable (WKNavigationActionPolicy) -> Void) {
        let target = navigationAction.request.url
        if isOwn(target) {
            decisionHandler(navigationAction.shouldPerformDownload ? .download : .allow)
        } else if ["about", "blob", "data"].contains(target?.scheme ?? "") {
            decisionHandler(.allow)
        } else {
            openExternally(target)
            decisionHandler(.cancel)
        }
    }

    // Respuestas con Content-Disposition: attachment o que WebKit no sabe mostrar se descargan.
    func webView(_ webView: WKWebView, decidePolicyFor navigationResponse: WKNavigationResponse,
                 decisionHandler: @escaping @MainActor @Sendable (WKNavigationResponsePolicy) -> Void) {
        let http = navigationResponse.response as? HTTPURLResponse
        let attachment = http?.value(forHTTPHeaderField: "Content-Disposition")?.lowercased().hasPrefix("attachment") == true
        decisionHandler(attachment || !navigationResponse.canShowMIMEType ? .download : .allow)
    }

    func webView(_ webView: WKWebView, navigationAction: WKNavigationAction, didBecome download: WKDownload) {
        download.delegate = self
    }

    func webView(_ webView: WKWebView, navigationResponse: WKNavigationResponse, didBecome download: WKDownload) {
        download.delegate = self
    }

    // target="_blank" y window.open: lo externo, al navegador de sistema. Lo propio, en la misma ventana.
    func webView(_ webView: WKWebView, createWebViewWith configuration: WKWebViewConfiguration,
                 for navigationAction: WKNavigationAction, windowFeatures: WKWindowFeatures) -> WKWebView? {
        if isOwn(navigationAction.request.url) {
            webView.load(navigationAction.request)
        } else {
            openExternally(navigationAction.request.url)
        }
        return nil
    }

    func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
        webView.reload()
    }

    // MARK: Descargas (MP4, variantes, PNG): panel de guardado que empieza en Descargas.

    func download(_ download: WKDownload, decideDestinationUsing response: URLResponse,
                  suggestedFilename: String, completionHandler: @escaping @MainActor @Sendable (URL?) -> Void) {
        let panel = NSSavePanel()
        panel.nameFieldStringValue = suggestedFilename
        panel.directoryURL = FileManager.default.urls(for: .downloadsDirectory, in: .userDomainMask).first
        panel.canCreateDirectories = true
        let key = ObjectIdentifier(download)
        let finish: @MainActor (NSApplication.ModalResponse) -> Void = { [weak self] result in
            guard result == .OK, let destination = panel.url else {
                completionHandler(nil)
                return
            }
            // El panel ya confirmó el reemplazo. WKDownload no escribe sobre un archivo existente.
            try? FileManager.default.removeItem(at: destination)
            self?.saved[key] = destination
            completionHandler(destination)
        }
        if let window {
            panel.beginSheetModal(for: window, completionHandler: finish)
        } else {
            finish(panel.runModal())
        }
    }

    func downloadDidFinish(_ download: WKDownload) {
        if let destination = saved.removeValue(forKey: ObjectIdentifier(download)) {
            NSWorkspace.shared.activateFileViewerSelecting([destination])
        }
    }

    func download(_ download: WKDownload, didFailWithError error: Error, resumeData: Data?) {
        saved.removeValue(forKey: ObjectIdentifier(download))
        let alert = NSAlert()
        alert.alertStyle = .warning
        alert.messageText = "No se pudo guardar el archivo."
        alert.informativeText = error.localizedDescription
        if let window { alert.beginSheetModal(for: window) } else { alert.runModal() }
    }

    // MARK: Subida de archivos (<input type=file>) y diálogos de JavaScript

    func webView(_ webView: WKWebView, runOpenPanelWith parameters: WKOpenPanelParameters,
                 initiatedByFrame frame: WKFrameInfo,
                 completionHandler: @escaping @MainActor @Sendable ([URL]?) -> Void) {
        let panel = NSOpenPanel()
        panel.allowsMultipleSelection = parameters.allowsMultipleSelection
        panel.canChooseDirectories = parameters.allowsDirectories
        panel.canChooseFiles = true
        let finish: @MainActor (NSApplication.ModalResponse) -> Void = { result in
            completionHandler(result == .OK ? panel.urls : nil)
        }
        if let window {
            panel.beginSheetModal(for: window, completionHandler: finish)
        } else {
            finish(panel.runModal())
        }
    }

    func webView(_ webView: WKWebView, runJavaScriptAlertPanelWithMessage message: String,
                 initiatedByFrame frame: WKFrameInfo, completionHandler: @escaping @MainActor @Sendable () -> Void) {
        let alert = NSAlert()
        alert.messageText = message
        alert.runModal()
        completionHandler()
    }

    func webView(_ webView: WKWebView, runJavaScriptConfirmPanelWithMessage message: String,
                 initiatedByFrame frame: WKFrameInfo, completionHandler: @escaping @MainActor @Sendable (Bool) -> Void) {
        let alert = NSAlert()
        alert.messageText = message
        alert.addButton(withTitle: "Aceptar")
        alert.addButton(withTitle: "Cancelar")
        completionHandler(alert.runModal() == .alertFirstButtonReturn)
    }

    // MARK: Menú

    private func installMenu() {
        typealias Entry = (title: String, action: Selector?, key: String, target: AnyObject?)
        let bar = NSMenu()
        func add(_ title: String, _ entries: [Entry]) {
            let item = NSMenuItem()
            let menu = NSMenu(title: title)
            for entry in entries {
                guard let action = entry.action else {
                    menu.addItem(.separator())
                    continue
                }
                let added = menu.addItem(withTitle: entry.title, action: action, keyEquivalent: entry.key)
                added.target = entry.target
            }
            bar.addItem(item)
            bar.setSubmenu(menu, for: item)
        }
        let line: Entry = ("", nil, "", nil)
        add("Ferimenty", [
            ("Acerca de Ferimenty", #selector(NSApplication.orderFrontStandardAboutPanel(_:)), "", NSApp),
            line,
            ("Abrir Ferimenty", #selector(openWindow), "n", self),
            ("Ver registro", #selector(openLog), "l", self),
            line,
            ("Ocultar Ferimenty", #selector(NSApplication.hide(_:)), "h", NSApp),
            line,
            ("Salir de Ferimenty", #selector(NSApplication.terminate(_:)), "q", NSApp)
        ])
        add("Edición", [
            ("Deshacer", Selector(("undo:")), "z", nil),
            ("Rehacer", Selector(("redo:")), "Z", nil),
            line,
            ("Cortar", #selector(NSText.cut(_:)), "x", nil),
            ("Copiar", #selector(NSText.copy(_:)), "c", nil),
            ("Pegar", #selector(NSText.paste(_:)), "v", nil),
            ("Seleccionar todo", #selector(NSText.selectAll(_:)), "a", nil)
        ])
        add("Ver", [
            ("Recargar", #selector(reload), "r", self),
            ("Pantalla completa", #selector(NSWindow.toggleFullScreen(_:)), "f", nil)
        ])
        add("Ventana", [
            ("Minimizar", #selector(NSWindow.performMiniaturize(_:)), "m", nil),
            ("Cerrar", #selector(NSWindow.performClose(_:)), "w", nil)
        ])
        NSApp.mainMenu = bar
    }

    @objc private func openWindow() {
        showWindow()
    }

    @objc private func reload() {
        webView?.reload()
    }

    @objc private func openLog() {
        NSWorkspace.shared.open(runtime.log)
    }

    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
        if !runtime.options.noBrowser && !flag { showWindow() }
        return true
    }

    /// Cerrar la ventana termina la aplicación y, con ella, el servidor local (`applicationWillTerminate`).
    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        !runtime.options.noBrowser
    }

    private func stopWithError(_ headline: String, detail: String) {
        timer?.invalidate()
        fputs("\(headline)\n\(detail)\n", stderr)
        if runtime.options.noBrowser {
            shutdown()
            exit(1)
        }
        NSApp.activate()
        window?.orderOut(nil)
        let alert = NSAlert()
        alert.alertStyle = .warning
        alert.messageText = headline
        alert.informativeText = detail.isEmpty ? "Registro: \(runtime.log.path)" : String(detail.suffix(3000))
        alert.runModal()
        NSApp.terminate(nil)
    }

    private func shutdown() {
        timer?.invalidate()
        if let child, child.isRunning {
            child.terminate()
            for _ in 0..<20 where child.isRunning { usleep(50_000) }
            if child.isRunning { kill(child.processIdentifier, SIGKILL) }
            child.waitUntilExit()
        }
        try? logHandle?.close()
        if lock >= 0 {
            Darwin.close(lock)
            lock = -1
        }
    }

    func applicationWillTerminate(_ notification: Notification) {
        shutdown()
    }
}

@main
struct Entry {
    @MainActor
    static func main() {
        do {
            let options = try Options(Array(CommandLine.arguments.dropFirst()))
            let runtime = try Runtime(options)
            if options.check {
                let problems = runtime.prerequisites()
                print("Perfil \(options.profile). Datos: \(runtime.data.path)")
                print(problems.isEmpty ? "Requisitos disponibles." : problems.joined(separator: "\n"))
                exit(problems.isEmpty ? 0 : 1)
            }
            let application = NSApplication.shared
            let launcher = Launcher(runtime)
            application.delegate = launcher
            application.setActivationPolicy(options.noBrowser ? .accessory : .regular)
            application.run()
        } catch {
            fputs("\(error.localizedDescription)\n", stderr)
            exit(1)
        }
    }
}
