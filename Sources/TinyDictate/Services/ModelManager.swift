import CTinyASR
import Foundation

struct RemoteTinyASRModel: Identifiable, Codable, Equatable {
    let id: String          // e.g. "en-ru-uk"
    let fileName: String    // e.g. "en-ru-uk.tzf.gz"
    let unpackedName: String // e.g. "en-ru-uk.tzf"
    let sizeBytes: Int64
    let sha: String
    let downloadURL: String

    var humanSize: String {
        let mb = Double(sizeBytes) / (1024.0 * 1024.0)
        return String(format: "%.1f МБ", mb)
    }

    var humanDescription: String {
        switch id {
        case "en-ru-uk": return "Русский, English, Українська"
        case "en-es-it-pt": return "English, Español, Italiano, Português"
        case "fr-de": return "Français, Deutsch"
        case "pl-cs-sk": return "Polski, Čeština, Slovenčina"
        case "tr-az": return "Türkçe, Azərbaycanca"
        case "zh": return "Китайский (中文)"
        case "ar": return "Арабский (العربية)"
        case "en-fa": return "English, Персидский (فارسی)"
        case "en-km": return "English, Кхмерский"
        case "hi-mr-ur": return "Хинди, Маратхи, Урду"
        case "id-ms": return "Индонезийский, Малайский"
        case "uz": return "Узбекский (латиница и кириллица)"
        default: return id
        }
    }
}

struct InstalledModelInfo: Codable, Equatable {
    let id: String
    let unpackedName: String
    let sha: String?
    let updatedAt: Date
    let isBundledOnly: Bool
}

struct TinyASRBuildInfo: Codable, Equatable {
    let tinyasrCommit: String
    let tinyasrDate: String
    let bundledModelSha: String?
    let bundledVadSha: String?
}

struct RemoteEngineStatus: Equatable {
    let latestCommit: String
    let latestDate: String
    let latestMessage: String
    let builtCommit: String?

    var hasEngineUpdate: Bool {
        guard let built = builtCommit, !built.isEmpty, built != "unknown" else { return false }
        return !latestCommit.hasPrefix(built) && !built.hasPrefix(latestCommit)
    }
}

private struct GitHubContentItem: Decodable {
    let name: String
    let size: Int64?
    let sha: String
    let download_url: String?
}

private struct GitHubCommitItem: Decodable {
    struct CommitDetail: Decodable {
        struct AuthorInfo: Decodable {
            let date: String
        }
        let message: String
        let committer: AuthorInfo
    }
    let sha: String
    let commit: CommitDetail
}

private struct LocalModelsManifest: Codable {
    var models: [String: InstalledModelInfo] = [:]
    var vadSha: String?
    var lastCheckedAt: Date?
}

enum ModelManagerError: LocalizedError {
    case invalidResponse
    case decompressionFailed
    case incompatibleModel(String)

    var errorDescription: String? {
        switch self {
        case .invalidResponse:
            return "Не удалось получить список моделей с GitHub (dkaraush/tinyasr)."
        case .decompressionFailed:
            return "Не удалось распаковать архив модели (.gz)."
        case .incompatibleModel(let reason):
            return "Модель несовместима с текущей версией движка tinyasr (\(reason)). Обновите и пересоберите приложение."
        }
    }
}

@MainActor
final class ModelManager: ObservableObject {
    @Published var remoteModels: [RemoteTinyASRModel] = []
    @Published var remoteVAD: RemoteTinyASRModel?
    @Published var installedModels: [String: InstalledModelInfo] = [:]
    @Published var installedVadSha: String?
    @Published var engineStatus: RemoteEngineStatus?
    @Published var isChecking: Bool = false
    @Published var downloadingModelID: String?
    @Published var downloadProgress: Double = 0
    @Published var lastCheckError: String?
    @Published var lastCheckedAt: Date?
    @Published var infoBanner: String?

    let modelsDirectory: URL
    private let manifestURL: URL
    private(set) var buildInfo: TinyASRBuildInfo?

    init() {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first!
        self.modelsDirectory = base.appendingPathComponent("TinyDictate/Models", isDirectory: true)
        self.manifestURL = modelsDirectory.appendingPathComponent("manifest.json")
        try? FileManager.default.createDirectory(at: modelsDirectory, withIntermediateDirectories: true)

        self.buildInfo = Self.loadBuildInfo()
        loadManifest()
        syncBundledDefaults()
    }

    private static func loadBuildInfo() -> TinyASRBuildInfo? {
        if let url = Bundle.main.url(forResource: "TinyASRBuildInfo", withExtension: "json"),
           let data = try? Data(contentsOf: url),
           let info = try? JSONDecoder().decode(TinyASRBuildInfo.self, from: data) {
            return info
        }
        return nil
    }

    private func loadManifest() {
        guard let data = try? Data(contentsOf: manifestURL),
              let manifest = try? JSONDecoder().decode(LocalModelsManifest.self, from: data) else {
            return
        }
        self.installedModels = manifest.models
        self.installedVadSha = manifest.vadSha
        self.lastCheckedAt = manifest.lastCheckedAt
    }

    private func saveManifest() {
        let manifest = LocalModelsManifest(
            models: installedModels,
            vadSha: installedVadSha,
            lastCheckedAt: lastCheckedAt
        )
        let enc = JSONEncoder()
        enc.outputFormatting = [.prettyPrinted, .sortedKeys]
        if let data = try? enc.encode(manifest) {
            try? data.write(to: manifestURL, options: .atomic)
        }
    }

    /// Registers bundled models if they exist and aren't overridden by a downloaded copy yet.
    func syncBundledDefaults() {
        let fm = FileManager.default
        if installedModels["en-ru-uk"] == nil {
            if resolveModelFile(modelID: "en-ru-uk") != nil {
                installedModels["en-ru-uk"] = InstalledModelInfo(
                    id: "en-ru-uk",
                    unpackedName: "en-ru-uk.tzf",
                    sha: buildInfo?.bundledModelSha,
                    updatedAt: Date(),
                    isBundledOnly: !fm.fileExists(atPath: modelsDirectory.appendingPathComponent("en-ru-uk.tzf").path)
                )
            }
        }
        if installedVadSha == nil {
            installedVadSha = buildInfo?.bundledVadSha
        }

        // Discover any extra .tzf files already placed in Application Support/TinyDictate/Models
        if let items = try? fm.contentsOfDirectory(at: modelsDirectory, includingPropertiesForKeys: nil) {
            for url in items where url.pathExtension == "tzf" {
                let id = url.deletingPathExtension().lastPathComponent
                if installedModels[id] == nil {
                    installedModels[id] = InstalledModelInfo(
                        id: id,
                        unpackedName: url.lastPathComponent,
                        sha: nil,
                        updatedAt: Date(),
                        isBundledOnly: false
                    )
                }
            }
        }
    }

    /// Resolves the best available path for a model (downloaded override first, then bundled, then dev vendor dir).
    func resolveModelFile(modelID: String) -> URL? {
        let fm = FileManager.default
        let fileName = "\(modelID).tzf"
        let userFile = modelsDirectory.appendingPathComponent(fileName)
        if fm.fileExists(atPath: userFile.path) {
            return userFile
        }
        for dir in fallbackDirectories() {
            let candidate = dir.appendingPathComponent(fileName)
            if fm.fileExists(atPath: candidate.path) {
                return candidate
            }
        }
        return nil
    }

    func resolveVADFile() -> URL? {
        let fm = FileManager.default
        let userFile = modelsDirectory.appendingPathComponent("silero_vad.onnx")
        if fm.fileExists(atPath: userFile.path) {
            return userFile
        }
        for dir in fallbackDirectories() {
            let candidate = dir.appendingPathComponent("silero_vad.onnx")
            if fm.fileExists(atPath: candidate.path) {
                return candidate
            }
        }
        return nil
    }

    private func fallbackDirectories() -> [URL] {
        var dirs: [URL] = []
        if let resURL = Bundle.main.resourceURL {
            dirs.append(resURL.appendingPathComponent("Models", isDirectory: true))
            dirs.append(resURL)
        }
        let execDir = URL(fileURLWithPath: CommandLine.arguments[0]).deletingLastPathComponent()
        dirs.append(execDir.appendingPathComponent("Models", isDirectory: true))
        let cwd = URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
        dirs.append(cwd.appendingPathComponent("vendor/models", isDirectory: true))
        let homeDev = FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent("Developer/tiny-dictate/vendor/models", isDirectory: true)
        dirs.append(homeDev)
        return dirs
    }

    func hasUpdate(for modelID: String) -> Bool {
        guard let remote = remoteModels.first(where: { $0.id == modelID }),
              let local = installedModels[modelID],
              let localSha = local.sha, !localSha.isEmpty else {
            return false
        }
        return remote.sha != localSha
    }

    var hasVADUpdate: Bool {
        guard let remoteVAD, let localSha = installedVadSha, !localSha.isEmpty else {
            return false
        }
        return remoteVAD.sha != localSha
    }

    var hasAnyUpdate: Bool {
        if engineStatus?.hasEngineUpdate == true { return true }
        if hasVADUpdate { return true }
        return installedModels.keys.contains { hasUpdate(for: $0) }
    }

    func shouldAutoCheck() -> Bool {
        guard let last = lastCheckedAt else { return true }
        return Date().timeIntervalSince(last) > 60 * 60 * 24 // 24h
    }

    func checkForUpdates() async {
        guard !isChecking else { return }
        isChecking = true
        lastCheckError = nil
        infoBanner = nil
        defer { isChecking = false }

        do {
            var modelsReq = URLRequest(url: URL(string: "https://api.github.com/repos/dkaraush/tinyasr/contents/models")!)
            modelsReq.setValue("TinyDictate/1.0", forHTTPHeaderField: "User-Agent")
            modelsReq.timeoutInterval = 15

            var commitReq = URLRequest(url: URL(string: "https://api.github.com/repos/dkaraush/tinyasr/commits?path=src&per_page=1")!)
            commitReq.setValue("TinyDictate/1.0", forHTTPHeaderField: "User-Agent")
            commitReq.timeoutInterval = 15

            let finalModelsReq = modelsReq
            let finalCommitReq = commitReq

            async let modelsPair = URLSession.shared.data(for: finalModelsReq)
            async let commitPair = URLSession.shared.data(for: finalCommitReq)

            let (modelsData, modelsResp) = try await modelsPair
            guard let http = modelsResp as? HTTPURLResponse, http.statusCode == 200 else {
                throw ModelManagerError.invalidResponse
            }

            let items = try JSONDecoder().decode([GitHubContentItem].self, from: modelsData)
            var parsedModels: [RemoteTinyASRModel] = []
            var foundVAD: RemoteTinyASRModel?

            for item in items {
                guard let url = item.download_url else { continue }
                if item.name == "silero_vad.onnx.gz" {
                    foundVAD = RemoteTinyASRModel(
                        id: "silero_vad",
                        fileName: item.name,
                        unpackedName: "silero_vad.onnx",
                        sizeBytes: item.size ?? 0,
                        sha: item.sha,
                        downloadURL: url
                    )
                } else if item.name.hasSuffix(".tzf.gz") {
                    let id = String(item.name.dropLast(".tzf.gz".count))
                    parsedModels.append(RemoteTinyASRModel(
                        id: id,
                        fileName: item.name,
                        unpackedName: "\(id).tzf",
                        sizeBytes: item.size ?? 0,
                        sha: item.sha,
                        downloadURL: url
                    ))
                }
            }

            // Keep en-ru-uk at the top for convenience
            parsedModels.sort { a, b in
                if a.id == "en-ru-uk" { return true }
                if b.id == "en-ru-uk" { return false }
                return a.id < b.id
            }

            self.remoteModels = parsedModels
            self.remoteVAD = foundVAD

            if let (commitData, commitResp) = try? await commitPair,
               let cHttp = commitResp as? HTTPURLResponse, cHttp.statusCode == 200,
               let commits = try? JSONDecoder().decode([GitHubCommitItem].self, from: commitData),
               let latest = commits.first {
                self.engineStatus = RemoteEngineStatus(
                    latestCommit: latest.sha,
                    latestDate: latest.commit.committer.date,
                    latestMessage: latest.commit.message.components(separatedBy: .newlines).first ?? "",
                    builtCommit: buildInfo?.tinyasrCommit
                )
            }

            self.lastCheckedAt = Date()
            saveManifest()

            if hasAnyUpdate {
                infoBanner = "Найдены обновления в dkaraush/tinyasr!"
            } else {
                infoBanner = "Установлены актуальные модели (\(parsedModels.count) доступно в каталоге)."
            }
        } catch {
            self.lastCheckError = error.localizedDescription
        }
    }

    func downloadAndInstall(model: RemoteTinyASRModel, validateWith engine: TinyASREngine) async throws {
        guard downloadingModelID == nil else { return }
        downloadingModelID = model.id
        downloadProgress = 0.05
        lastCheckError = nil
        infoBanner = nil
        defer {
            downloadingModelID = nil
            downloadProgress = 0
        }

        guard let url = URL(string: model.downloadURL) else {
            throw ModelManagerError.invalidResponse
        }

        let tmpDir = FileManager.default.temporaryDirectory.appendingPathComponent("TinyDictate-dl-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: tmpDir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: tmpDir) }

        let gzPath = tmpDir.appendingPathComponent(model.fileName)
        let unpackedPath = tmpDir.appendingPathComponent(model.unpackedName)

        try await downloadFileWithProgress(from: url, to: gzPath, expectedSize: model.sizeBytes)
        downloadProgress = 0.85

        try await Task.detached(priority: .userInitiated) {
            try Self.gunzipFile(from: gzPath, to: unpackedPath)
        }.value
        downloadProgress = 0.92

        // Validate compatibility with compiled tinyasr before installing
        if model.id == "silero_vad" {
            if let currentASR = resolveModelFile(modelID: "en-ru-uk") ?? installedModels.keys.compactMap({ resolveModelFile(modelID: $0) }).first {
                do {
                    try await engine.validatePair(asrURL: currentASR, vadURL: unpackedPath)
                } catch {
                    throw ModelManagerError.incompatibleModel(error.localizedDescription)
                }
            }
        } else if let vadURL = resolveVADFile() {
            do {
                try await engine.validatePair(asrURL: unpackedPath, vadURL: vadURL)
            } catch {
                throw ModelManagerError.incompatibleModel(error.localizedDescription)
            }
        }

        let finalURL = modelsDirectory.appendingPathComponent(model.unpackedName)
        if FileManager.default.fileExists(atPath: finalURL.path) {
            _ = try FileManager.default.replaceItemAt(finalURL, withItemAt: unpackedPath)
        } else {
            try FileManager.default.moveItem(at: unpackedPath, to: finalURL)
        }

        if model.id == "silero_vad" {
            installedVadSha = model.sha
        } else {
            installedModels[model.id] = InstalledModelInfo(
                id: model.id,
                unpackedName: model.unpackedName,
                sha: model.sha,
                updatedAt: Date(),
                isBundledOnly: false
            )
        }
        saveManifest()
        downloadProgress = 1.0
        infoBanner = "Модель «\(model.id)» установлена и проверена."
    }

    func removeDownloadedModel(modelID: String) {
        let file = modelsDirectory.appendingPathComponent("\(modelID).tzf")
        try? FileManager.default.removeItem(at: file)
        installedModels.removeValue(forKey: modelID)
        syncBundledDefaults()
        saveManifest()
    }

    private func downloadFileWithProgress(from url: URL, to destination: URL, expectedSize: Int64) async throws {
        var req = URLRequest(url: url)
        req.setValue("TinyDictate/1.0", forHTTPHeaderField: "User-Agent")
        let (asyncBytes, response) = try await URLSession.shared.bytes(for: req)
        guard let http = response as? HTTPURLResponse, (200..<300).contains(http.statusCode) else {
            throw ModelManagerError.invalidResponse
        }

        let total = http.expectedContentLength > 0 ? http.expectedContentLength : max(expectedSize, 1)
        FileManager.default.createFile(atPath: destination.path, contents: nil)
        let handle = try FileHandle(forWritingTo: destination)
        defer { try? handle.close() }

        var buffer = Data()
        buffer.reserveCapacity(65_536)
        var received: Int64 = 0
        var lastReported: Double = 0

        for try await byte in asyncBytes {
            buffer.append(byte)
            received += 1
            if buffer.count >= 65_536 {
                try handle.write(contentsOf: buffer)
                buffer.removeAll(keepingCapacity: true)
                let p = min(0.82, Double(received) / Double(total) * 0.82)
                if p - lastReported >= 0.02 {
                    lastReported = p
                    self.downloadProgress = p
                }
            }
        }
        if !buffer.isEmpty {
            try handle.write(contentsOf: buffer)
        }
    }

    private nonisolated static func gunzipFile(from gzURL: URL, to destURL: URL) throws {
        FileManager.default.createFile(atPath: destURL.path, contents: nil)
        let outHandle = try FileHandle(forWritingTo: destURL)
        defer { try? outHandle.close() }

        let proc = Process()
        proc.executableURL = URL(fileURLWithPath: "/usr/bin/gunzip")
        proc.arguments = ["-c", gzURL.path]
        proc.standardOutput = outHandle
        try proc.run()
        proc.waitUntilExit()
        if proc.terminationStatus != 0 {
            throw ModelManagerError.decompressionFailed
        }
    }
}
