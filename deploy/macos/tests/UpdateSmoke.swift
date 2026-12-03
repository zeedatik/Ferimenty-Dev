import AppKit
import Foundation

private final class FixtureTransport: URLProtocol {
    static var responses: [String: Data] = [:]

    override class func canInit(with request: URLRequest) -> Bool { true }

    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }

    override func startLoading() {
        guard let url = request.url, let body = Self.responses[url.path],
              let reply = HTTPURLResponse(url: url, statusCode: 200, httpVersion: "HTTP/1.1", headerFields: nil) else {
            client?.urlProtocol(self, didFailWithError: URLError(.resourceUnavailable))
            return
        }
        client?.urlProtocol(self, didReceive: reply, cacheStoragePolicy: .notAllowed)
        client?.urlProtocol(self, didLoad: body)
        client?.urlProtocolDidFinishLoading(self)
    }

    override func stopLoading() {}
}

@main
struct UpdateSmoke {
    @MainActor
    static func main() async throws {
        let args = CommandLine.arguments
        let installed = URL(fileURLWithPath: args[1])
        let package = URL(fileURLWithPath: args[3])
        let payload = try Data(contentsOf: URL(fileURLWithPath: args[2]))
        let archive = try Data(contentsOf: package)
        let path = "/versiones/0.2.0/" + package.lastPathComponent
        let settings = URLSessionConfiguration.ephemeral
        settings.protocolClasses = [FixtureTransport.self]
        let updater = AppUpdates(bundle: Bundle(url: installed)!)!
        FixtureTransport.responses = ["/actualizacion.json": payload, path: archive + Data([0xff])]
        do {
            _ = try await updater.stage(for: installed, configuration: settings)
            fatalError("aceptó un archivo alterado")
        } catch {}
        FixtureTransport.responses[path] = archive
        guard let staged = try await updater.stage(for: installed, configuration: settings) else {
            fatalError("no preparó el paquete nuevo")
        }
        defer { staged.remove() }
        func executable(at bundle: URL) -> String {
            (try? String(contentsOf: bundle.appendingPathComponent("Contents/MacOS/Ferimenty"), encoding: .utf8)) ?? ""
        }
        precondition(executable(at: installed).contains("old"))
        try staged.swap(with: installed)
        precondition(executable(at: installed).contains("new"))
        precondition(executable(at: staged.bundle).contains("old"))
        let marker = installed.deletingLastPathComponent().appendingPathComponent("launch-confirmed")
        let launch = NSWorkspace.OpenConfiguration()
        launch.createsNewApplicationInstance = true
        launch.activates = false
        launch.addsToRecentItems = false
        launch.arguments = [marker.path]
        let replacement = try await NSWorkspace.shared.openApplication(at: installed, configuration: launch)
        for _ in 0..<40 where !FileManager.default.fileExists(atPath: marker.path) {
            try await Task.sleep(for: .milliseconds(100))
        }
        let launchedVersion = try String(contentsOf: marker, encoding: .utf8)
        precondition(launchedVersion == "new")
        replacement.terminate()
        try staged.swap(with: installed)
        precondition(executable(at: installed).contains("old"))
        print("Swift: verificación del paquete firmado, rechazo al alterar el ZIP, reemplazo, relanzamiento y restauración.")
    }
}
