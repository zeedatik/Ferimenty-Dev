import AppKit
import Darwin
import Foundation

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
            case "--no-browser":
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
final class Launcher: NSObject, NSApplicationDelegate {
    let runtime: Runtime
    private var child: Process?
    private var timer: Timer?
    private var signals: [DispatchSourceSignal] = []
    private var url: URL?
    private var logHandle: FileHandle?
    private var lock: Int32 = -1
    private var deadline = Date()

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
            print("\(prefix)\(ready.absoluteString)")
            fflush(stdout)
            if !runtime.options.noBrowser { openBrowser() }
        } else if Date() > deadline {
            stopWithError("El servidor tardó demasiado en iniciar.", detail: output)
        }
    }

    private func installMenu() {
        let bar = NSMenu()
        let item = NSMenuItem()
        let menu = NSMenu(title: "Ferimenty")
        for (title, action, key) in [
            ("Abrir Ferimenty", #selector(openBrowser), "o"),
            ("Ver registro", #selector(openLog), "l"),
            ("Salir de Ferimenty", #selector(NSApplication.terminate(_:)), "q")
        ] {
            let entry = menu.addItem(withTitle: title, action: action, keyEquivalent: key)
            entry.target = action == #selector(NSApplication.terminate(_:)) ? NSApp : self
        }
        bar.addItem(item)
        bar.setSubmenu(menu, for: item)
        NSApp.mainMenu = bar
    }

    @objc private func openBrowser() {
        if let url { NSWorkspace.shared.open(url) }
    }

    @objc private func openLog() {
        NSWorkspace.shared.open(runtime.log)
    }

    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
        openBrowser()
        return true
    }

    private func stopWithError(_ headline: String, detail: String) {
        timer?.invalidate()
        fputs("\(headline)\n\(detail)\n", stderr)
        if runtime.options.noBrowser {
            shutdown()
            exit(1)
        }
        NSApp.activate()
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
