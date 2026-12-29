import AppKit
import Darwin
import Foundation
import Security
import WebKit

struct LaunchError: LocalizedError {
    let message: String
    var errorDescription: String? { message }
}

struct Options {
    var profile: String?
    var data: URL?
    var noBrowser = false
    var check = false
    var checkWebView = false
    var checkTheme = false

    init(_ arguments: [String]) throws {
        var options = arguments.makeIterator()
        while let option = options.next() {
            switch option {
            case "--profile":
                guard let value = options.next(),
                      ["dev-mac", "media", "fake"].contains(value)
                        || (value.hasPrefix("/") && value.hasSuffix(".toml")) else {
                    throw LaunchError(message: "Usa --profile dev-mac, media, fake o una ruta absoluta a un TOML.")
                }
                profile = value
            case "--data-dir":
                guard let value = options.next(), !value.hasPrefix("--"), !value.isEmpty else {
                    throw LaunchError(message: "--data-dir necesita una ruta.")
                }
                data = URL(fileURLWithPath: value, isDirectory: true)
            case "--no-browser", "--no-window":
                noBrowser = true
            case "--check-webview":
                noBrowser = true
                checkWebView = true
            case "--check-theme":
                noBrowser = true
                checkWebView = true
                checkTheme = true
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
    let profile: String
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

        let saved = data.appendingPathComponent("perfil.toml").path
        profile = options.profile ?? (FileManager.default.fileExists(atPath: saved) ? saved : "dev-mac")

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

    func command(_ executable: String, _ args: [String], includeErrors: Bool = false) -> (ok: Bool, data: Data) {
        let process = Process()
        let output = Pipe()
        process.executableURL = URL(fileURLWithPath: executable)
        process.arguments = args
        process.environment = environment
        process.standardOutput = output
        process.standardError = includeErrors ? output : FileHandle.nullDevice
        do {
            try process.run()
            let data = output.fileHandleForReading.readDataToEndOfFile()
            process.waitUntilExit()
            return (process.terminationStatus == 0, data)
        } catch {
            return (false, Data())
        }
    }

    func prerequisites(checkModel: Bool = false) -> [String] {
        let fs = FileManager.default
        var missing: [String] = []
        if !fs.isExecutableFile(atPath: binary.path)
            || !fs.fileExists(atPath: front.appendingPathComponent("index.html").path) {
            missing.append("Ferimenty.app está incompleta. Vuelve a construir el paquete.")
        }
        guard profile != "fake" else { return missing }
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
        if profile == "dev-mac" &&
            (!fs.isExecutableFile(atPath: "/usr/bin/say") || !fs.isExecutableFile(atPath: "/usr/bin/afconvert")) {
            missing.append("La voz local usa say y afconvert de macOS.")
        }
        guard checkModel else { return missing }
        let llm = command(binary.path, ["check-llm", "--profile", profile], includeErrors: true)
        if !llm.ok {
            let detail = String(decoding: llm.data, as: UTF8.self).trimmingCharacters(in: .whitespacesAndNewlines)
            missing.append(detail.isEmpty ? "No se pudo comprobar Ollama." : detail)
        }
        return missing
    }
}

private enum Theme: String {
    case light, dark

    @MainActor
    var appearance: NSAppearance? { NSAppearance(named: self == .dark ? .darkAqua : .aqua) }
}

@MainActor
final class Launcher: NSObject, NSApplicationDelegate, NSWindowDelegate, WKNavigationDelegate, WKUIDelegate, WKDownloadDelegate, WKScriptMessageHandlerWithReply, NSMenuItemValidation {
    let runtime: Runtime
    private var child: Process?
    private var timer: Timer?
    private var signals: [DispatchSourceSignal] = []
    private var url: URL?
    private var logHandle: FileHandle?
    private var tlsDirectory: URL?
    private var tlsCertificate: SecCertificate?
    private var lock: Int32 = -1
    private var deadline = Date()
    private var window: NSWindow?
    private var webView: WKWebView?
    private var frontLoaded = false
    private let themeFile: URL
    private var theme: Theme
    private var saved: [ObjectIdentifier: URL] = [:]
    private var checkingUpdates = false

    init(_ runtime: Runtime) {
        self.runtime = runtime
        let themeFile = runtime.data.appendingPathComponent("tema.txt")
        self.themeFile = themeFile
        self.theme = (try? String(contentsOf: themeFile, encoding: .utf8))
            .flatMap(Theme.init(rawValue:)) ?? .light
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        installMenu()
        let problems = runtime.prerequisites()
        guard problems.isEmpty else {
            stopWithError("Revisa los requisitos para abrir Ferimenty.", detail: problems.joined(separator: "\n\n"))
            return
        }
        startRuntime()
        if !runtime.options.noBrowser { fetchUpdates(showStatus: false) }
    }

    private func startRuntime() {
        do {
            try start()
            if !runtime.options.noBrowser { showWindow() }
            timer = Timer.scheduledTimer(timeInterval: 0.25, target: self, selector: #selector(poll), userInfo: nil, repeats: true)
        } catch {
            stopWithError("No se inició Ferimenty.", detail: error.localizedDescription)
        }
    }

    private func prepareTLS() throws -> (certificate: URL, key: URL) {
        let directory = FileManager.default.temporaryDirectory
            .appendingPathComponent("ferimenty-tls-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: false,
                                                attributes: [.posixPermissions: 0o700])
        tlsDirectory = directory
        let config = directory.appendingPathComponent("certificate.conf")
        let certificate = directory.appendingPathComponent("certificate.pem")
        let der = directory.appendingPathComponent("certificate.der")
        let key = directory.appendingPathComponent("private-key.pem")
        try """
        [req]
        prompt = no
        distinguished_name = dn
        x509_extensions = server
        [dn]
        CN = Ferimenty
        [server]
        subjectAltName = IP:127.0.0.1
        keyUsage = critical,digitalSignature,keyEncipherment
        extendedKeyUsage = serverAuth
        """.write(to: config, atomically: true, encoding: .utf8)
        guard runtime.command("/usr/bin/openssl", ["req", "-new", "-x509", "-days", "30", "-nodes",
            "-newkey", "rsa:2048", "-sha256",
            "-config", config.path, "-keyout", key.path, "-out", certificate.path]).ok,
              runtime.command("/usr/bin/openssl", ["x509", "-in", certificate.path,
                 "-outform", "DER", "-out", der.path]).ok,
              let pinned = SecCertificateCreateWithData(nil, try Data(contentsOf: der) as CFData) else {
            throw LaunchError(message: "No se pudo crear el certificado HTTPS local.")
        }
        tlsCertificate = pinned
        return (certificate, key)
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
        let tls = try prepareTLS()
        let process = Process()
        process.executableURL = runtime.binary
        process.currentDirectoryURL = runtime.resources
        process.arguments = ["serve", "--profile", runtime.profile, "--bind", "127.0.0.1:0",
                             "--data-dir", runtime.data.path, "--front-dir", runtime.front.path,
                             "--tls-cert", tls.certificate.path, "--tls-key", tls.key.path]
        process.environment = runtime.environment
        process.standardInput = FileHandle.nullDevice
        process.standardError = logHandle
        process.standardOutput = logHandle
        try process.run()
        child = process
        deadline = Date().addingTimeInterval(12)
        if signals.isEmpty {
            for number in [SIGINT, SIGTERM] {
                signal(number, SIG_IGN)
                let source = DispatchSource.makeSignalSource(signal: number, queue: .main)
                source.setEventHandler { NSApp.terminate(nil) }
                source.resume()
                signals.append(source)
            }
        }
    }

    @objc private func poll() {
        if url != nil && child?.isRunning == true {
            if runtime.options.checkWebView && Date() > deadline {
                stopWithError("WebKit tardó demasiado en cargar Ferimenty.", detail: "")
            }
            return
        }
        let output = (try? String(contentsOf: runtime.log, encoding: .utf8)) ?? ""
        guard child?.isRunning == true else {
            stopWithError("El servidor de Ferimenty se cerró.", detail: output)
            return
        }
        guard url == nil else { return }
        let prefix = "Ferimenty disponible en "
        if let line = output.split(separator: "\n").first(where: { $0.hasPrefix(prefix) }),
           let ready = URL(string: String(line.dropFirst(prefix.count))),
           ready.scheme == "https", ready.host == "127.0.0.1", ready.port != nil {
            url = ready
            // Solo para el smoke y la consola: la ventana nunca muestra puerto ni URL.
            if let tlsDirectory {
                try? FileManager.default.removeItem(at: tlsDirectory.appendingPathComponent("private-key.pem"))
            }
            if runtime.options.noBrowser, let tlsDirectory {
                print("Certificado HTTPS local: \(tlsDirectory.appendingPathComponent("certificate.pem").path)")
            }
            print("\(prefix)\(ready.absoluteString)")
            fflush(stdout)
            if !runtime.options.noBrowser || runtime.options.checkWebView {
                deadline = Date().addingTimeInterval(20)
                loadFront()
            }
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
        window.appearance = theme.appearance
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
        guard let url else { return }
        let view: WKWebView
        if let webView {
            view = webView
        } else {
            let configuration = WKWebViewConfiguration()
            configuration.applicationNameForUserAgent = userAgentTag
            // Sin esto WKWebView no ofrece pantalla completa al video (ni el botón de la página ni el control).
            configuration.preferences.isElementFullscreenEnabled = true
            let controller = configuration.userContentController
            controller.addScriptMessageHandler(self, contentWorld: .page, name: "ferimentyTheme")
            injectTheme(in: controller)
            view = WKWebView(frame: .zero, configuration: configuration)
            view.navigationDelegate = self
            view.uiDelegate = self
            webView = view
        }
        window?.contentView = view
        window?.makeFirstResponder(view)
        if view.url == nil { view.load(URLRequest(url: url)) }
    }

    private func injectTheme(in controller: WKUserContentController) {
        controller.removeAllUserScripts()
        controller.addUserScript(WKUserScript(
            source: "window.ferimentyInitialTheme = '\(theme.rawValue)';",
            injectionTime: .atDocumentStart,
            forMainFrameOnly: true
        ))
    }

    func userContentController(_ userContentController: WKUserContentController,
                               didReceive message: WKScriptMessage,
                               replyHandler: @escaping (Any?, String?) -> Void) {
        guard message.frameInfo.isMainFrame, isOwn(message.frameInfo.request.url),
              let value = message.body as? String, let selected = Theme(rawValue: value) else {
            replyHandler(nil, "Tema inválido.")
            return
        }
        do {
            try selected.rawValue.write(to: themeFile, atomically: true, encoding: .utf8)
            theme = selected
            window?.appearance = selected.appearance
            injectTheme(in: userContentController)
            replyHandler(true, nil)
        } catch {
            replyHandler(nil, "No se pudo guardar el tema.")
        }
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        frontLoaded = true
        guard runtime.options.checkWebView else { return }
        Task {
            do {
                if webView.url?.path == "/proyecto.html" {
                    let opened = try await webView.callAsyncJavaScript("""
                        const deadline = Date.now() + 22000;
                        while (document.querySelector('#cabecera')?.getAttribute('aria-busy') === 'true'
                               && Date.now() < deadline) {
                            await new Promise(resolve => setTimeout(resolve, 50));
                        }
                        return document.querySelectorAll('#etapas .stage').length === 5
                            && document.querySelector('#actualizar-proyecto')?.href === location.href;
                        """, contentWorld: .page)
                    guard opened as? Bool == true else {
                        throw LaunchError(message: "La ficha no cargó sus cinco etapas en WebKit.")
                    }
                    print("WKWebView abrió el proyecto y comprobó las cinco etapas y Actualizar.")
                    NSApp.terminate(nil)
                    return
                }
                let value = try await webView.callAsyncJavaScript("""
                    const response = await fetch('/api/sistema');
                    const report = await response.json();
                    const panel = document.querySelector('#salud');
                    while (panel?.getAttribute('aria-busy') === 'true') {
                        await new Promise(resolve => setTimeout(resolve, 25));
                    }
                    const shown = panel?.textContent ?? '';
                    return location.protocol === 'https:' && document.title.includes('Ferimenty')
                        && response.ok && shown.includes(report.version)
                        && (!report.llm || shown.includes(report.llm.endpoint));
                    """, contentWorld: .page)
                guard value as? Bool == true else {
                    throw LaunchError(message: "El front o su API no respondió por HTTPS.")
                }
                let focus = try await webView.callAsyncJavaScript("""
                    const button = document.querySelector('#btn-nuevo');
                    const form = document.querySelector('#form-nuevo');
                    const name = document.querySelector('#f-nombre');
                    const errors = document.querySelector('#nuevo-errores');
                    button.click();
                    const onOpen = document.activeElement === name && errors.getClientRects().length === 0;
                    form.requestSubmit();
                    const onError = document.activeElement === errors && errors.querySelector('[role="alert"]');
                    document.querySelector('#dlg-nuevo').close();
                    button.click();
                    return Boolean(onOpen && onError && document.activeElement === name
                        && errors.getClientRects().length === 0 && !name.hasAttribute('aria-invalid'));
                    """, contentWorld: .page)
                guard focus as? Bool == true else {
                    throw LaunchError(message: "El diálogo Nuevo proyecto mostró un estado de foco inesperado.")
                }
                if runtime.options.checkTheme {
                    let before = theme
                    let after: Theme = before == .dark ? .light : .dark
                    let result = try await webView.callAsyncJavaScript("""
                        document.querySelector('#dlg-nuevo').close();
                        const root = document.documentElement;
                        const button = document.querySelector('#tema-oscuro');
                        const matches = (name) => root.dataset.theme === name
                            && getComputedStyle(root).colorScheme === name
                            && button.getAttribute('aria-pressed') === String(name === 'dark');
                        if (!matches(before)) return false;
                        button.click();
                        for (let attempt = 0; attempt < 80; attempt++) {
                            if (matches(after)) return true;
                            await new Promise(resolve => setTimeout(resolve, 25));
                        }
                        return false;
                        """, arguments: ["before": before.rawValue, "after": after.rawValue], contentWorld: .page)
                    let saved = try String(contentsOf: themeFile, encoding: .utf8)
                    guard result as? Bool == true, saved == after.rawValue else {
                        throw LaunchError(message: "El tema de la ventana no se aplicó o no se guardó.")
                    }
                    print("WKWebView leyó el tema \(before.rawValue) y guardó \(after.rawValue).")
                }
                print("WKWebView comprobó el panel por HTTPS y el foco de Nuevo proyecto.")
                let project = try await webView.callAsyncJavaScript("""
                    const projects = await (await fetch('/api/proyectos')).json();
                    return projects.length ? '/proyecto.html?id=' + encodeURIComponent(projects[0].id) : '';
                    """, contentWorld: .page)
                if let path = project as? String, !path.isEmpty,
                   let url = URL(string: path, relativeTo: webView.url)?.absoluteURL {
                    webView.load(URLRequest(url: url))
                } else {
                    NSApp.terminate(nil)
                }
            } catch {
                self.stopWithError("WebKit no pudo verificar la API HTTPS de Ferimenty.", detail: error.localizedDescription)
            }
        }
    }

    func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!,
                 withError error: any Error) {
        guard !frontLoaded, (error as NSError).code != NSURLErrorCancelled else { return }
        stopWithError("WebKit no pudo cargar Ferimenty.", detail: error.localizedDescription)
    }

    private func isOwn(_ target: URL?) -> Bool {
        guard let target, let url else { return false }
        return target.scheme == url.scheme && target.host == url.host && target.port == url.port
    }

    private func openExternally(_ target: URL?) {
        guard let target, ["https", "mailto"].contains(target.scheme?.lowercased() ?? "") else { return }
        NSWorkspace.shared.open(target)
    }

    func webView(_ webView: WKWebView, didReceive challenge: URLAuthenticationChallenge,
                 completionHandler: @escaping @MainActor @Sendable (URLSession.AuthChallengeDisposition, URLCredential?) -> Void) {
        let space = challenge.protectionSpace
        guard space.host == "127.0.0.1" else {
            completionHandler(.performDefaultHandling, nil)
            return
        }
        guard space.authenticationMethod == NSURLAuthenticationMethodServerTrust,
              let url, space.port == url.port, space.protocol == "https",
              let trust = space.serverTrust, let tlsCertificate,
              let leaf = (SecTrustCopyCertificateChain(trust) as? [SecCertificate])?.first,
              SecCertificateCopyData(leaf) as Data == SecCertificateCopyData(tlsCertificate) as Data,
              SecTrustSetAnchorCertificates(trust, [tlsCertificate] as CFArray) == errSecSuccess,
              SecTrustSetAnchorCertificatesOnly(trust, true) == errSecSuccess,
              SecTrustEvaluateWithError(trust, nil) else {
            completionHandler(.cancelAuthenticationChallenge, nil)
            return
        }
        completionHandler(.useCredential, URLCredential(trust: trust))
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
            ("Buscar actualizaciones…", #selector(checkForUpdates), "", self),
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
            ("Modo oscuro", #selector(toggleTheme), "", self),
            ("Recargar", #selector(reload), "r", self),
            ("Pantalla completa", #selector(NSWindow.toggleFullScreen(_:)), "f", nil)
        ])
        add("Ventana", [
            ("Minimizar", #selector(NSWindow.performMiniaturize(_:)), "m", nil),
            ("Cerrar", #selector(NSWindow.performClose(_:)), "w", nil)
        ])
        NSApp.mainMenu = bar
    }

    func validateMenuItem(_ menuItem: NSMenuItem) -> Bool {
        if menuItem.action == #selector(toggleTheme) {
            menuItem.state = theme == .dark ? .on : .off
            return frontLoaded
        }
        return true
    }

    @objc private func toggleTheme() {
        webView?.evaluateJavaScript("document.getElementById('tema-oscuro')?.click();", completionHandler: nil)
    }

    @objc private func checkForUpdates() {
        fetchUpdates(showStatus: true)
    }

    private func fetchUpdates(showStatus: Bool) {
        guard !checkingUpdates else { return }
        guard let updates = AppUpdates() else {
            if showStatus { updateNotice("Esta compilación no tiene canal de actualizaciones.") }
            return
        }
        checkingUpdates = true
        let bundle = Bundle.main.bundleURL.resolvingSymlinksInPath()
        Task {
            defer { checkingUpdates = false }
            do {
                guard let staged = try await updates.stage(for: bundle) else {
                    if showStatus { updateNotice("Tienes la última versión disponible.") }
                    return
                }
                let alert = NSAlert()
                alert.messageText = "Ferimenty \(staged.version) está listo para instalarse."
                alert.informativeText = "Termina las generaciones en curso antes de instalar. Ferimenty se reiniciará."
                alert.addButton(withTitle: "Instalar y reiniciar")
                alert.addButton(withTitle: "Ahora no")
                guard alert.runModal() == .alertFirstButtonReturn else {
                    staged.remove()
                    return
                }
                await installUpdate(staged, at: bundle)
            } catch {
                if showStatus { updateNotice("No se pudo preparar la actualización.", detail: error.localizedDescription) }
            }
        }
    }

    private func installUpdate(_ staged: AppUpdates.Staged, at bundle: URL) async {
        do {
            let launcher = staged.bundle.appendingPathComponent("Contents/MacOS/Ferimenty")
            let preflight = runtime.command(launcher.path, ["--profile", runtime.profile, "--check"])
            guard preflight.ok else {
                let message = String(decoding: preflight.data.suffix(3_000), as: UTF8.self)
                throw LaunchError(message: message.isEmpty ? "No respondió la nueva versión." : message)
            }
        } catch {
            staged.remove()
            updateNotice("No se pudo preparar la nueva versión.", detail: error.localizedDescription)
            return
        }
        shutdown()
        do {
            try staged.swap(with: bundle)
        } catch {
            staged.remove()
            url = nil
            startRuntime()
            updateNotice("No se pudo instalar la actualización.", detail: error.localizedDescription)
            return
        }
        let configuration = NSWorkspace.OpenConfiguration()
        configuration.createsNewApplicationInstance = true
        configuration.arguments = Array(CommandLine.arguments.dropFirst())
        do {
            _ = try await NSWorkspace.shared.openApplication(at: bundle, configuration: configuration)
            staged.remove()
            NSApp.terminate(nil)
        } catch {
            do {
                try staged.swap(with: bundle)
                staged.remove()
                url = nil
                startRuntime()
                updateNotice("Ferimenty recuperó la versión anterior.", detail: error.localizedDescription)
            } catch {
                updateNotice("No se pudo reiniciar Ferimenty.", detail: "La copia anterior quedó en \(staged.bundle.path).")
                NSApp.terminate(nil)
            }
        }
    }

    private func updateNotice(_ title: String, detail: String = "") {
        let alert = NSAlert()
        alert.messageText = title
        alert.informativeText = detail
        alert.runModal()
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

    /// Esquema `ferimenty://`. Solo se acepta la ruta exacta `ferimenty://cuenta-vinculada`, sin datos: la web la abre
    /// al terminar de vincular la cuenta. Trae la app al frente y recarga la vista para que el estado se actualice.
    /// Cualquier otra URL (otro host, ruta, parámetros, usuario o puerto) se ignora.
    static func isAccountLinkedURL(_ url: URL) -> Bool {
        guard url.scheme?.lowercased() == "ferimenty",
              url.host?.lowercased() == "cuenta-vinculada",
              url.path.isEmpty || url.path == "/",
              url.query == nil, url.fragment == nil, url.user == nil, url.password == nil, url.port == nil else { return false }
        return true
    }

    func application(_ application: NSApplication, open urls: [URL]) {
        guard !runtime.options.noBrowser, urls.contains(where: Launcher.isAccountLinkedURL) else { return }
        showWindow()
        webView?.reload()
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
        webView?.configuration.userContentController.removeScriptMessageHandler(forName: "ferimentyTheme", contentWorld: .page)
        if let child, child.isRunning {
            child.terminate()
            for _ in 0..<20 where child.isRunning { usleep(50_000) }
            if child.isRunning { kill(child.processIdentifier, SIGKILL) }
            child.waitUntilExit()
        }
        if let tlsDirectory {
            try? FileManager.default.removeItem(at: tlsDirectory)
            self.tlsDirectory = nil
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
                let problems = runtime.prerequisites(checkModel: true)
                print("Perfil \(runtime.profile). Datos: \(runtime.data.path)")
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
