// Teclas del reproductor en un WKWebView real (el de la app de Mac), con NSEvent nativos y los mocks.
// Uso (desde la raíz): d=$(mktemp -d) && xcrun swiftc -swift-version 5 scripts/check-player-keys-webkit.swift -o $d/t && $d/t; rm -rf $d
// La ventana queda fuera de la pantalla y la app no se activa. Con `--pantalla-completa` prueba además la
// pantalla completa, que sí ocupa la pantalla unos segundos.
import AppKit
import WebKit

let puerto = 8794
let raiz = URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
let temporal = FileManager.default.temporaryDirectory.appendingPathComponent("fer-teclas-wk-\(getpid())")
var fallos = 0
func ok(_ condicion: Bool, _ mensaje: String) {
    if !condicion { fallos += 1 }
    print(condicion ? "  ok:" : "  FALLO:", mensaje)
}

func proceso(_ argumentos: [String]) -> Process {
    let p = Process()
    p.executableURL = URL(fileURLWithPath: "/usr/bin/env")
    p.arguments = argumentos
    var entorno = ProcessInfo.processInfo.environment
    entorno["TMPDIR"] = temporal.path
    p.environment = entorno
    p.standardOutput = FileHandle.nullDevice
    return p
}

/// Fuera de la pantalla y sin activar la app; para WebKit se comporta como la ventana principal.
final class Ventana: NSWindow {
    override var isKeyWindow: Bool { true }
    override var isMainWindow: Bool { true }
    override var canBecomeKey: Bool { true }
    override func constrainFrameRect(_ frameRect: NSRect, to screen: NSScreen?) -> NSRect { frameRect }
}

@MainActor
final class Prueba {
    let ventana: Ventana
    let web: WKWebView
    let v = "document.querySelector('#resultado video')"

    init() {
        // Como en Launcher.swift.
        let configuracion = WKWebViewConfiguration()
        configuracion.preferences.isElementFullscreenEnabled = true
        configuracion.websiteDataStore = .nonPersistent()
        web = WKWebView(frame: NSRect(x: 0, y: 0, width: 1180, height: 820), configuration: configuracion)
        ventana = Ventana(contentRect: NSRect(x: -20000, y: -20000, width: 1180, height: 820),
                          styleMask: [.borderless], backing: .buffered, defer: false)
        // Sin esto WebKit da la ventana de fuera de pantalla por oculta y no dibuja los controles del video.
        web.setValue(false, forKey: "windowOcclusionDetectionEnabled")
        ventana.contentView = web
        ventana.orderBack(nil)
        ventana.makeFirstResponder(web)
    }

    @discardableResult
    func js(_ codigo: String) async -> Any? {
        do { return try await web.evaluateJavaScript(codigo) } catch { return nil }
    }
    func cierto(_ codigo: String) async -> Bool { (await js(codigo) as? Bool) ?? false }
    func numero(_ codigo: String) async -> Double { (await js(codigo) as? Double) ?? -1 }
    func dormir(_ ms: UInt64) async { try? await Task.sleep(nanoseconds: ms * 1_000_000) }
    func esperar(_ codigo: String) async -> Bool {
        for _ in 0..<100 {
            if await cierto(codigo) { return true }
            await dormir(100)
        }
        return false
    }

    func tecla(_ nombre: String, _ extra: NSEvent.ModifierFlags = []) async {
        let (caracteres, codigo, propias): (String, UInt16, NSEvent.ModifierFlags) = switch nombre {
        case "ArrowLeft": ("\u{F702}", 123, [.numericPad, .function])
        case "ArrowRight": ("\u{F703}", 124, [.numericPad, .function])
        case "<": ("<", 43, [.shift])
        default: (">", 47, [.shift])
        }
        // En pantalla completa WebKit mueve la vista a su propia ventana.
        let destino = web.window ?? ventana
        for tipo in [NSEvent.EventType.keyDown, .keyUp] {
            let evento = NSEvent.keyEvent(with: tipo, location: .zero, modifierFlags: propias.union(extra),
                timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: destino.windowNumber, context: nil,
                characters: caracteres, charactersIgnoringModifiers: caracteres, isARepeat: false, keyCode: codigo)!
            destino.sendEvent(evento)
        }
        await dormir(400)
    }

    /// Clic nativo en el punto (x, y) del documento visible (origen arriba a la izquierda).
    func clic(_ x: Double, _ y: Double) async {
        let punto = web.convert(NSPoint(x: x, y: web.isFlipped ? y : web.bounds.height - y), to: nil)
        for tipo in [NSEvent.EventType.mouseMoved, .leftMouseDown, .leftMouseUp] {
            let evento = NSEvent.mouseEvent(with: tipo, location: punto, modifierFlags: [],
                timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: ventana.windowNumber, context: nil,
                eventNumber: 0, clickCount: tipo == .mouseMoved ? 0 : 1, pressure: tipo == .leftMouseDown ? 1 : 0)!
            switch tipo {
            case .leftMouseDown: web.mouseDown(with: evento)
            case .leftMouseUp: web.mouseUp(with: evento)
            default: web.mouseMoved(with: evento)
            }
            await dormir(150)
        }
        await dormir(500)
    }

    func poner(_ t: Double) async {
        await js("\(v).pause(); \(v).currentTime = \(t)")
        _ = await esperar("!\(v).seeking && Math.abs(\(v).currentTime - \(t)) < 0.05")
        await dormir(150)
    }

    func caso(_ nombre: String, _ t: String, _ esperado: Double, desde: Double = 15,
              extra: NSEvent.ModifierFlags = [], mover: Bool = true) async {
        await poner(desde)
        if mover { await js("if (!document.fullscreenElement && !document.webkitFullscreenElement) \(v).scrollIntoView({ block: 'center', behavior: 'instant' })") }
        await dormir(150)
        await js("window.__saltos = 0")
        await tecla(t, extra)
        let despues = await numero("\(v).currentTime")
        let saltos = Int(await numero("window.__saltos"))
        let previstos = esperado == desde ? 0 : 1
        ok(abs(despues - esperado) < 0.05 && saltos == previstos,
           "\(nombre): \(t) desde \(desde) -> \(String(format: "%.2f", despues)), \(saltos) salto(s) (esperado \(esperado))")
    }

    func correr(_ completa: Bool) async throws {
        let base = "http://127.0.0.1:\(puerto)"
        var proyecto: String?
        for _ in 0..<50 where proyecto == nil {
            if let (datos, _) = try? await URLSession.shared.data(from: URL(string: base + "/api/proyectos")!),
               let raiz = try? JSONSerialization.jsonObject(with: datos) {
                let lista = (raiz as? [[String: Any]]) ?? ((raiz as? [String: Any])?.values.compactMap { $0 as? [[String: Any]] }.first ?? [])
                for p in lista {
                    guard let id = p["id"] as? String,
                          let (r, _) = try? await URLSession.shared.data(from: URL(string: "\(base)/api/proyectos/\(id)/renders")!),
                          String(decoding: r, as: UTF8.self).contains("\"video_v") else { continue }
                    proyecto = id
                    break
                }
            } else {
                await dormir(100)
            }
        }
        guard let proyecto else { ok(false, "el mock no tiene un proyecto con video"); return }
        web.load(URLRequest(url: URL(string: "\(base)/proyecto.html?id=\(proyecto)")!))
        guard await esperar("\(v) !== null && \(v).readyState >= 1") else { ok(false, "el video no cargó"); return }
        await dormir(1200)
        await js("document.addEventListener('seeking', () => { window.__saltos = (window.__saltos || 0) + 1; }, true)")
        let cuerpo = "document.activeElement?.blur()"
        let enfocado = "document.activeElement === \(v)"

        await js(cuerpo)
        await caso("foco en el cuerpo", "ArrowRight", 20)
        await caso("foco en el cuerpo", "ArrowLeft", 10)
        await caso("foco en el cuerpo", ">", 20)
        await caso("foco en el cuerpo", "<", 10)
        await caso("no baja de 0", "ArrowLeft", 0, desde: 2)
        await caso("no pasa del final", "ArrowRight", await numero("\(v).duration"), desde: 38)
        await caso("con Meta no intercepta", "ArrowRight", 15, extra: .command)

        await js("\(v).focus()")
        ok(await cierto(enfocado), "el video admite el foco")
        await caso("foco en el video", "ArrowRight", 20)
        await caso("foco en el video", "ArrowLeft", 10)
        await caso("foco en el video", ">", 20)

        // Controles nativos de WebKit, con clics reales: fila inferior (-15 s, reproducir, +15 s, barra) y
        // silencio arriba a la derecha. Cada clic comprueba que el control hizo lo suyo.
        let controles: [(String, (Double, Double) -> (Double, Double), String)] = [
            ("reproducir", { _, h in (62, h - 30) }, "!\(v).paused"),
            ("-15 s", { _, h in (34, h - 30) }, "\(v).currentTime < 1"),
            ("+15 s", { _, h in (90, h - 30) }, "Math.abs(\(v).currentTime - 30) < 1"),
            ("la barra", { w, h in (155 + (w - 288) * 0.8, h - 30) }, "\(v).currentTime > 25"),
            ("silencio", { w, _ in (w - 26, 29) }, "\(v).muted"),
            ("la imagen", { w, h in (w / 2, h / 3) }, "!\(v).paused"),
        ]
        for (nombre, punto, efecto) in controles {
            await js(cuerpo)
            await poner(15)
            await js("\(v).muted = false; \(v).scrollIntoView({ block: 'center', behavior: 'instant' })")
            await dormir(600)
            let l = await numero("\(v).getBoundingClientRect().left"), t = await numero("\(v).getBoundingClientRect().top")
            let (x, y) = punto(await numero("\(v).getBoundingClientRect().width"), await numero("\(v).getBoundingClientRect().height"))
            await clic(l + x, t + y)
            let bien = await cierto(efecto)
            let estado = await js("\(v).currentTime.toFixed(2) + ' s, ' + (\(v).paused ? 'en pausa' : 'sonando')") as? String ?? "?"
            ok(bien, "el control nativo \(nombre) responde al clic (\(estado))")
            await caso("tras pulsar \(nombre)", "ArrowRight", 20)
            await caso("tras pulsar \(nombre)", "ArrowLeft", 10)
        }

        await js("const c = Object.assign(document.createElement('input'), { id: 'campo', value: 'hola' }); document.body.append(c); c.focus({ preventScroll: true })")
        ok(await cierto("document.activeElement.id === 'campo'"), "el campo tiene el foco")
        await caso("en un campo de texto", "ArrowRight", 15)
        await caso("en un campo de texto", "<", 15)
        await js("document.getElementById('campo').remove()")

        let elemento = await cierto("!!(document.fullscreenEnabled || document.webkitFullscreenEnabled)")
        let nativa = await cierto("!!\(v).webkitSupportsFullscreen")
        print("  (pantalla completa en este WKWebView: de elemento \(elemento), nativa de video \(nativa))")
        guard completa, elemento || nativa else { return }
        NSApp.activate(ignoringOtherApps: true)
        await js(cuerpo)
        await js("[...document.querySelectorAll('#resultado .result-tools button')].at(-1).click()")
        let dentro = await esperar("!!(document.fullscreenElement || document.webkitFullscreenElement || \(v).webkitDisplayingFullscreen)")
        ok(dentro, "el botón entra en pantalla completa")
        if dentro {
            await dormir(1500)
            ok(web.window !== ventana, "la vista pasó a la ventana de pantalla completa")
            await caso("pantalla completa", "ArrowRight", 20, mover: false)
            await caso("pantalla completa", "ArrowLeft", 10, mover: false)
            await caso("pantalla completa", ">", 20, mover: false)
            await js("\(v).focus()")
            await caso("pantalla completa con foco en el video", "<", 10, mover: false)
            await js("document.exitFullscreen ? document.exitFullscreen() : \(v).webkitExitFullscreen()")
            await dormir(1500)
        }
    }
}

try FileManager.default.createDirectory(at: temporal, withIntermediateDirectories: true)
// El mock reutiliza esta muestra de su carpeta temporal: 40 s para poder saltar.
let ffmpeg = proceso(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", "color=c=0x1e2026:s=270x480:d=40:r=15", "-f", "lavfi", "-i", "anullsrc=r=22050:cl=mono", "-t", "40", "-c:v", "libx264", "-g", "15", "-pix_fmt", "yuv420p", "-c:a", "aac", "-shortest", temporal.appendingPathComponent("ferimenty-mock-muestra.mp4").path])
try ffmpeg.run()
ffmpeg.waitUntilExit()
let mock = proceso(["node", raiz.appendingPathComponent("front/mocks/server.mjs").path, "--port", String(puerto)])
try mock.run()

let app = NSApplication.shared
app.setActivationPolicy(.accessory)
Task { @MainActor in
    try? await Prueba().correr(CommandLine.arguments.contains("--pantalla-completa"))
    mock.terminate()
    try? FileManager.default.removeItem(at: temporal)
    print(fallos == 0 ? "todo bien" : "\(fallos) fallos")
    exit(fallos == 0 ? 0 : 1)
}
DispatchQueue.main.asyncAfter(deadline: .now() + 150) { mock.terminate(); print("tiempo agotado"); exit(2) }
app.run()
