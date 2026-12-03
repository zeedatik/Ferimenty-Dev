import AppKit
import CryptoKit
import Darwin
import Foundation

private struct UpdateError: LocalizedError {
    let message: String
    var errorDescription: String? { message }
}

struct AppUpdates {
    private let bundleIdentifier: String
    private let origin: URL
    private let key: Curve25519.Signing.PublicKey
    private let current: Version

    struct Version: Comparable {
        let parts: [UInt64]

        init?(_ raw: String) {
            let fields = raw.split(separator: ".", omittingEmptySubsequences: false)
            let parsed = fields.compactMap { UInt64($0) }
            guard fields.count == 3, parsed.count == 3,
                  parsed.map(String.init).joined(separator: ".") == raw else { return nil }
            parts = parsed
        }

        static func < (lhs: Version, rhs: Version) -> Bool {
            lhs.parts.lexicographicallyPrecedes(rhs.parts)
        }
    }

    private struct Envelope: Decodable {
        let carga: String
        let firma: String
    }

    private struct Manifest: Decodable {
        let version: String
        let min_supported: String
        let fecha_expira: String
        let archivos: [Archive]
    }

    private struct Archive: Decodable {
        let plataforma: String
        let url: String
        let sha256: String
        let tamaño: UInt64
    }

    struct Staged {
        let directory: URL
        let bundle: URL
        let version: String

        func swap(with installed: URL) throws {
            let result = installed.withUnsafeFileSystemRepresentation { dst in
                bundle.withUnsafeFileSystemRepresentation { src in
                    renameatx_np(AT_FDCWD, src, AT_FDCWD, dst, UInt32(RENAME_SWAP))
                }
            }
            guard result == 0 else {
                throw UpdateError(message: "No se pudo reemplazar la aplicación (error \(errno)).")
            }
        }

        func remove() { try? FileManager.default.removeItem(at: directory) }
    }

    init?(bundle: Bundle = .main) {
        guard let address = bundle.object(forInfoDictionaryKey: "FerimentyUpdatesOrigin") as? String,
              let url = URL(string: address), url.scheme == "https", url.host != nil,
              url.user == nil, url.password == nil, url.query == nil, url.fragment == nil,
              url.path.isEmpty || url.path == "/",
              let raw = bundle.object(forInfoDictionaryKey: "FerimentyUpdatesKey") as? String,
              let data = Data(base64Encoded: raw),
              let publicKey = try? Curve25519.Signing.PublicKey(rawRepresentation: data),
              let installed = bundle.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String,
              let current = Version(installed),
              let identifier = bundle.bundleIdentifier else { return nil }
        bundleIdentifier = identifier
        origin = url
        key = publicKey
        self.current = current
    }

    func stage(for installed: URL, configuration: URLSessionConfiguration = .ephemeral) async throws -> Staged? {
        let session = URLSession(configuration: configuration, delegate: UpdateTransport(), delegateQueue: nil)
        defer { session.finishTasksAndInvalidate() }
        let (envelope, response) = try await session.bytes(for: request(origin.appendingPathComponent("actualizacion.json")))
        try check(response)
        var document = Data()
        for try await byte in envelope {
            guard document.count < 24_576 else { throw invalid() }
            document.append(byte)
        }
        let release = try JSONDecoder().decode(Envelope.self, from: document)
        guard let body = base64url(release.carga), let signature = base64url(release.firma),
              key.isValidSignature(signature, for: body) else { throw invalid() }
        let manifest = try JSONDecoder().decode(Manifest.self, from: body)
        let calendar = ISO8601DateFormatter()
        calendar.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        let now = Date()
        guard let version = Version(manifest.version), let minimum = Version(manifest.min_supported),
              version >= minimum, let expires = calendar.date(from: manifest.fecha_expira),
              expires > now, expires.timeIntervalSince(now) <= 30 * 86_400 else { throw invalid() }
        guard version >= current else { throw UpdateError(message: "El canal ofrece una versión anterior.") }
        guard version > current else { return nil }
        guard current >= minimum else {
            throw UpdateError(message: "Esta versión requiere descargar el nuevo instalador desde el sitio oficial.")
        }
        let targets = manifest.archivos.filter { $0.plataforma == "macos-arm64" }
        guard let target = targets.first else { return nil }
        let prefix = "/versiones/\(manifest.version)/"
        guard targets.count == 1, target.url.hasPrefix(prefix),
              target.url.dropFirst(prefix.count).range(
                  of: #"^Ferimenty-[a-zA-Z0-9_.-]+\.zip$"#, options: .regularExpression
              ) != nil,
              target.sha256.range(of: #"^[0-9a-f]{64}$"#, options: .regularExpression) != nil,
              (1...2_000_000_000).contains(target.tamaño),
              let url = URL(string: target.url, relativeTo: origin)?.absoluteURL else { throw invalid() }
        let (file, packageResponse) = try await session.download(for: request(url))
        defer { try? FileManager.default.removeItem(at: file) }
        try check(packageResponse)
        return try unpack(file, target: target, manifest: manifest, installed: installed)
    }

    private func unpack(_ zip: URL, target: Archive, manifest: Manifest, installed: URL) throws -> Staged {
        let fm = FileManager.default
        let details = try zip.resourceValues(forKeys: [.fileSizeKey])
        guard details.fileSize.map(UInt64.init) == target.tamaño else { throw invalid() }
        let handle = try FileHandle(forReadingFrom: zip)
        defer { try? handle.close() }
        var hash = SHA256()
        while let chunk = try handle.read(upToCount: 512 * 1024), !chunk.isEmpty { hash.update(data: chunk) }
        let hex = hash.finalize().map { String(format: "%02x", $0) }.joined()
        guard hex == target.sha256 else { throw invalid() }

        let directory = installed.deletingLastPathComponent()
            .appendingPathComponent(".ferimenty-update-\(UUID().uuidString)", isDirectory: true)
        try fm.createDirectory(at: directory, withIntermediateDirectories: false, attributes: [.posixPermissions: 0o700])
        let staged = Staged(directory: directory, bundle: directory.appendingPathComponent("Ferimenty.app"), version: manifest.version)
        do {
            let process = Process()
            process.executableURL = URL(fileURLWithPath: "/usr/bin/ditto")
            process.arguments = ["-x", "-k", zip.path, directory.path]
            try process.run()
            process.waitUntilExit()
            let values = try staged.bundle.resourceValues(forKeys: [.isDirectoryKey, .isSymbolicLinkKey])
            guard process.terminationStatus == 0, values.isDirectory == true, values.isSymbolicLink == false,
                  let bundle = Bundle(url: staged.bundle), bundle.bundleIdentifier == bundleIdentifier,
                  bundle.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String == manifest.version,
                  bundle.executableURL.map({ fm.isExecutableFile(atPath: $0.path) }) == true else { throw invalid() }
            return staged
        } catch {
            staged.remove()
            throw error
        }
    }

    private func request(_ url: URL) -> URLRequest {
        URLRequest(url: url, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 20)
    }

    private func check(_ response: URLResponse) throws {
        guard let http = response as? HTTPURLResponse, http.statusCode == 200 else {
            throw UpdateError(message: "El servidor de actualizaciones no está disponible.")
        }
    }

    private func invalid() -> UpdateError {
        UpdateError(message: "No se pudo verificar la autenticidad o vigencia de la actualización.")
    }

    private func base64url(_ value: String) -> Data? {
        let normal = value.replacingOccurrences(of: "-", with: "+").replacingOccurrences(of: "_", with: "/")
        return Data(base64Encoded: normal + String(repeating: "=", count: (4 - normal.count % 4) % 4))
    }
}

private final class UpdateTransport: NSObject, URLSessionDownloadDelegate {
    func urlSession(_ session: URLSession, downloadTask: URLSessionDownloadTask,
                    didFinishDownloadingTo location: URL) {}

    func urlSession(_ session: URLSession, downloadTask: URLSessionDownloadTask,
                    didWriteData bytesWritten: Int64, totalBytesWritten: Int64,
                    totalBytesExpectedToWrite: Int64) {
        if max(totalBytesWritten, totalBytesExpectedToWrite) > 2_000_000_000 { downloadTask.cancel() }
    }

    func urlSession(_ session: URLSession, task: URLSessionTask,
                    willPerformHTTPRedirection response: HTTPURLResponse, newRequest request: URLRequest,
                    completionHandler: @escaping (URLRequest?) -> Void) {
        completionHandler(nil)
    }
}
