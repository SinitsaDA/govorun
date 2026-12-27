import CTinyASR
import CryptoKit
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
        Self.description(for: id)
    }

    static func description(for id: String) -> String {
        switch id {
        case "am": return "Амхарский (አማርኛ)"
        case "ar": return "Арабский (العربية, 12 диалектов)"
        case "be": return "Белорусский (Беларуская)"
        case "bg-sr-hr-bs-sl-mk": return "Български, Српски, Hrvatski, Bosanski, Slovenščina, Македонски"
        case "bn": return "Бенгальский (বাংলা)"
        case "el": return "Греческий (Ελληνικά)"
        case "en-es-it-pt": return "English, Español, Italiano, Português"
        case "en-fa": return "English, Персидский (فارسی)"
        case "en-km": return "English, Кхмерский (ខ្មែរ)"
        case "en-ru-uk": return "Русский, English, Українська"
        case "fa": return "Персидский (فارسی)"
        case "fr-de": return "Français, Deutsch"
        case "gu-bn-pa-si-or-as": return "Гуджарати, Бенгальский, Пенджаби, Сингальский, Ория, Ассамский"
        case "he": return "Иврит (עברית)"
        case "hi-mr-ur": return "Хинди, Маратхи, Урду"
        case "hu-fi-et": return "Magyar, Suomi, Eesti"
        case "id-ms": return "Индонезийский, Малайский"
        case "ja": return "Японский (日本語: кандзи, хирагана, катакана)"
        case "ka-hy": return "Грузинский (ქართული), Армянский (Հայերեն)"
        case "kk-ky": return "Казахский (Қазақша), Киргизский (Кыргызча)"
        case "ko": return "Корейский (한국어)"
        case "ku": return "Курдский (Курманджи, Сорани)"
        case "lt-lv": return "Lietuvių, Latviešu"
        case "mn": return "Монгольский (Монгол)"
        case "my": return "Бирманский (မြန်မာ)"
        case "nl-sv-no-da-is-af": return "Nederlands, Svenska, Norsk, Dansk, Íslenska, Afrikaans"
        case "pl-cs-sk": return "Polski, Čeština, Slovenčina"
        case "ro-sq": return "Română, Shqip"
        case "ta-te-kn-ml": return "Тамильский, Телугу, Каннада, Малаялам"
        case "tg": return "Таджикский (Тоҷикӣ)"
        case "th-lo": return "Тайский (ไทย), Лаосский (ລາວ)"
        case "tk": return "Туркменский (Türkmençe)"
        case "tr-az": return "Türkçe, Azərbaycanca"
        case "tt-ba": return "Татарский (Татарча), Башкирский (Башҡортса)"
        case "uz": return "Узбекский (латиница и кириллица), English"
        case "vi": return "Вьетнамский (Tiếng Việt)"
        case "yue": return "Кантонский (粵語)"
        case "zh": return "Китайский (中文: упрощённый и традиционный)"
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

struct RemoteAppRelease: Codable, Equatable {
    let tag: String
    let version: String
    let htmlURL: String
    let dmgURL: String?

    static func currentAppVersion() -> String {
        (Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String) ?? "2.2.4"
    }

    static func isNewerVersion(_ remote: String, than current: String) -> Bool {
        func parseParts(_ s: String) -> ([Int], String?)? {
            let trimmed = s.trimmingCharacters(in: .whitespacesAndNewlines)
            let noV: String
            if trimmed.hasPrefix("v") || trimmed.hasPrefix("V") {
                noV = String(trimmed.dropFirst())
            } else {
                noV = trimmed
            }
            guard !noV.isEmpty else { return nil }
            let core: String
            let pre: String?
            if let dash = noV.firstIndex(of: "-") {
                core = String(noV[..<dash])
                let tail = String(noV[noV.index(after: dash)...])
                pre = tail.isEmpty ? nil : tail
            } else {
                core = noV
                pre = nil
            }
            var nums: [Int] = []
            for seg in core.split(separator: ".", omittingEmptySubsequences: false) {
                guard let n = Int(seg) else { return nil }
                nums.append(n)
            }
            return (nums, pre)
        }
        guard let (r, rPre) = parseParts(remote),
              let (c, cPre) = parseParts(current) else {
            return false
        }
        let len = max(r.count, c.count)
        for i in 0..<len {
            let rv = i < r.count ? r[i] : 0
            let cv = i < c.count ? c[i] : 0
            if rv != cv { return rv > cv }
        }
        return rPre == nil && cPre != nil
    }

    var isUpdateAvailable: Bool {
        Self.isNewerVersion(version, than: Self.currentAppVersion())
    }
}

private struct GitHubReleaseItem: Decodable {
    struct Asset: Decodable {
        let name: String
        let browser_download_url: String
    }
    let tag_name: String
    let html_url: String
    let draft: Bool?
    let prerelease: Bool?
    let assets: [Asset]?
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
    var cachedRemoteModels: [RemoteTinyASRModel]?
    var cachedRemoteVAD: RemoteTinyASRModel?
    var cachedAppRelease: RemoteAppRelease?
}

enum ModelManagerError: LocalizedError {
    case invalidResponse
    case httpError(Int)
    case rateLimited
    case untrustedDownloadURL
    case invalidModelIdentifier
    case fileTooLarge
    case integrityCheckFailed
    case decompressionFailed
    case incompatibleModel(String)

    var errorDescription: String? {
        switch self {
        case .invalidResponse:
            return "Не удалось получить список моделей с GitHub (dkaraush/tinyasr)."
        case .httpError(let code):
            return "GitHub вернул ошибку HTTP \(code)."
        case .rateLimited:
            return "Превышен лимит запросов к GitHub API (HTTP 403/429). Попробуйте через несколько минут."
        case .untrustedDownloadURL:
            return "Заблокирована загрузка с недоверенного адреса (разрешены только HTTPS-хосты GitHub)."
        case .invalidModelIdentifier:
            return "Некорректное имя файла модели."
        case .fileTooLarge:
            return "Размер файла модели превышает допустимый предел безопасности."
        case .integrityCheckFailed:
            return "Проверка целостности (SHA) скачанного файла не пройдена — загрузка отменена."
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
    @Published var latestAppRelease: RemoteAppRelease?
    @Published var isChecking: Bool = false
    @Published var downloadingModelID: String?
    @Published var downloadProgress: Double = 0
    @Published var lastCheckError: String?
    @Published var lastCheckedAt: Date?
    @Published var infoBanner: String?

    let modelsDirectory: URL
    private let manifestURL: URL
    private(set) var buildInfo: TinyASRBuildInfo?

    private nonisolated static let pinnedTinyASRCommit = "27a9038d667b49350b529dfcadb45c210f98be75"
    private nonisolated static let allowedDownloadHosts: Set<String> = [
        "raw.githubusercontent.com",
        "github.com",
        "api.github.com",
        "objects.githubusercontent.com",
        "release-assets.githubusercontent.com"
    ]
    private nonisolated static let maxDownloadBytes: Int64 = 150 * 1024 * 1024  // 150 MB cap for compressed archive
    private nonisolated static let maxUnpackedBytes: Int64 = 220 * 1024 * 1024  // 220 MB cap against gzip bombs

    init(modelsDirectory customDirectory: URL? = nil) {
        let fm = FileManager.default
        if let customDirectory {
            self.modelsDirectory = customDirectory
        } else {
            let base = fm.urls(for: .applicationSupportDirectory, in: .userDomainMask).first!
            let appDir = base.appendingPathComponent("Govorun", isDirectory: true)
            self.modelsDirectory = appDir.appendingPathComponent("Models", isDirectory: true)
            try? fm.createDirectory(at: appDir, withIntermediateDirectories: true)
            try? fm.setAttributes([.posixPermissions: 0o700], ofItemAtPath: appDir.path)
        }
        self.manifestURL = modelsDirectory.appendingPathComponent("manifest.json")

        try? fm.createDirectory(at: modelsDirectory, withIntermediateDirectories: true)
        try? fm.setAttributes([.posixPermissions: 0o700], ofItemAtPath: modelsDirectory.path)
        try? fm.setAttributes([.posixPermissions: 0o600], ofItemAtPath: manifestURL.path)

        self.buildInfo = Self.loadBuildInfo()
        loadManifest()
        syncBundledDefaults()
    }

    // MARK: - Validation Helpers

    nonisolated static func isAllowedDownloadURL(_ url: URL) -> Bool {
        guard url.scheme?.lowercased() == "https",
              let host = url.host?.lowercased(),
              allowedDownloadHosts.contains(host) else {
            return false
        }
        return true
    }

    nonisolated static func isValidModelID(_ id: String) -> Bool {
        guard !id.isEmpty, id.count <= 48 else { return false }
        let pattern = "^[a-z0-9][a-z0-9_-]*$"
        return id.range(of: pattern, options: .regularExpression) != nil
    }

    nonisolated static func isValidShaHex(_ sha: String) -> Bool {
        guard sha.count == 40 else { return false }
        return sha.range(of: "^[0-9a-fA-F]{40}$", options: .regularExpression) != nil
    }

    private func safePathInsideModelsDirectory(fileName: String) -> URL? {
        guard !fileName.isEmpty,
              !fileName.contains("/"),
              !fileName.contains("\\"),
              !fileName.contains("..") else {
            return nil
        }
        let rootResolved = modelsDirectory.resolvingSymlinksInPath().standardizedFileURL
        let candidate = rootResolved.appendingPathComponent(fileName).standardizedFileURL
        let rootPrefix = rootResolved.path.hasSuffix("/") ? rootResolved.path : rootResolved.path + "/"
        guard candidate.path.hasPrefix(rootPrefix) else {
            return nil
        }
        return candidate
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
        self.installedModels = manifest.models.filter { Self.isValidModelID($0.key) }
        self.installedVadSha = manifest.vadSha
        self.lastCheckedAt = manifest.lastCheckedAt
        self.remoteModels = manifest.cachedRemoteModels ?? []
        self.remoteVAD = manifest.cachedRemoteVAD
        if let rel = manifest.cachedAppRelease, rel.isUpdateAvailable {
            self.latestAppRelease = rel
        }
    }

    private func saveManifest() {
        let manifest = LocalModelsManifest(
            models: installedModels,
            vadSha: installedVadSha,
            lastCheckedAt: lastCheckedAt,
            cachedRemoteModels: remoteModels.isEmpty ? nil : remoteModels,
            cachedRemoteVAD: remoteVAD,
            cachedAppRelease: latestAppRelease
        )
        let enc = JSONEncoder()
        enc.outputFormatting = [.prettyPrinted, .sortedKeys]
        if let data = try? enc.encode(manifest) {
            try? data.write(to: manifestURL, options: .atomic)
            try? FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: manifestURL.path)
        }
    }

    func syncBundledDefaults() {
        let fm = FileManager.default
        var changed = false

        // Prune manifest entries whose files no longer exist on disk first
        for (id, info) in installedModels where !info.isBundledOnly {
            let path = modelsDirectory.appendingPathComponent(info.unpackedName).path
            if !fm.fileExists(atPath: path) {
                installedModels.removeValue(forKey: id)
                changed = true
            }
        }

        let userDefaultModel = modelsDirectory.appendingPathComponent("en-ru-uk.tzf")
        let hasUserDefaultModel = fm.fileExists(atPath: userDefaultModel.path)
        if !hasUserDefaultModel, resolveModelFile(modelID: "en-ru-uk") != nil {
            let bundledSha = buildInfo?.bundledModelSha
            let prev = installedModels["en-ru-uk"]
            if prev == nil || prev?.isBundledOnly == true && prev?.sha != bundledSha {
                installedModels["en-ru-uk"] = InstalledModelInfo(
                    id: "en-ru-uk",
                    unpackedName: "en-ru-uk.tzf",
                    sha: bundledSha,
                    updatedAt: Date(),
                    isBundledOnly: true
                )
                changed = true
            }
        }

        let userVAD = modelsDirectory.appendingPathComponent("silero_vad.onnx")
        if !fm.fileExists(atPath: userVAD.path),
           let bundledVadSha = buildInfo?.bundledVadSha, !bundledVadSha.isEmpty,
           installedVadSha != bundledVadSha {
            installedVadSha = bundledVadSha
            changed = true
        }

        if let items = try? fm.contentsOfDirectory(at: modelsDirectory, includingPropertiesForKeys: nil) {
            for url in items where url.pathExtension == "tzf" {
                let id = url.deletingPathExtension().lastPathComponent
                guard Self.isValidModelID(id) else { continue }
                if installedModels[id] == nil || installedModels[id]?.isBundledOnly == true {
                    let prevSha = installedModels[id]?.isBundledOnly == false ? installedModels[id]?.sha : nil
                    installedModels[id] = InstalledModelInfo(
                        id: id,
                        unpackedName: url.lastPathComponent,
                        sha: prevSha,
                        updatedAt: Date(),
                        isBundledOnly: false
                    )
                    changed = true
                }
            }
        }

        if changed {
            saveManifest()
        }
    }

    func resolveModelFile(modelID: String) -> URL? {
        guard Self.isValidModelID(modelID) else { return nil }
        let fm = FileManager.default
        let fileName = "\(modelID).tzf"
        if let userFile = safePathInsideModelsDirectory(fileName: fileName),
           fm.fileExists(atPath: userFile.path) {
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
        if let userFile = safePathInsideModelsDirectory(fileName: "silero_vad.onnx"),
           fm.fileExists(atPath: userFile.path) {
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
        #if DEBUG
        let cwd = URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
        dirs.append(cwd.appendingPathComponent("vendor/models", isDirectory: true))
        #endif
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

    var hasModelOrVadUpdate: Bool {
        if hasVADUpdate { return true }
        return installedModels.keys.contains { hasUpdate(for: $0) }
    }

    var hasAnyUpdate: Bool {
        if latestAppRelease?.isUpdateAvailable == true { return true }
        return hasModelOrVadUpdate
    }

    func shouldAutoCheck() -> Bool {
        guard let last = lastCheckedAt else { return true }
        return Date().timeIntervalSince(last) > 60 * 60 * 24
    }

    func checkForUpdates(offlineMode: Bool = false) async {
        if offlineMode {
            infoBanner = "Включён режим «Полностью офлайн» — проверка отключена."
            return
        }
        guard !isChecking else { return }
        isChecking = true
        lastCheckError = nil
        infoBanner = nil
        defer { isChecking = false }

        do {
            let pinnedCommit: String
            if let c = buildInfo?.tinyasrCommit, c.count >= 7, c != "unknown" {
                pinnedCommit = c
            } else {
                pinnedCommit = Self.pinnedTinyASRCommit
            }
            var modelsReq = URLRequest(url: URL(string: "https://api.github.com/repos/dkaraush/tinyasr/contents/models?ref=\(pinnedCommit)")!)
            modelsReq.setValue("Govorun/\(RemoteAppRelease.currentAppVersion())", forHTTPHeaderField: "User-Agent")
            modelsReq.timeoutInterval = 15

            var relReq = URLRequest(url: URL(string: "https://api.github.com/repos/SinitsaDA/govorun/releases?per_page=50")!)
            relReq.setValue("Govorun/\(RemoteAppRelease.currentAppVersion())", forHTTPHeaderField: "User-Agent")
            relReq.timeoutInterval = 15

            let finalModelsReq = modelsReq
            let finalRelReq = relReq

            async let modelsPair = URLSession.shared.data(for: finalModelsReq)
            async let relPair = URLSession.shared.data(for: finalRelReq)

            let (modelsData, modelsResp) = try await modelsPair
            guard let http = modelsResp as? HTTPURLResponse else {
                throw ModelManagerError.invalidResponse
            }
            if http.statusCode == 403 || http.statusCode == 429 {
                throw ModelManagerError.rateLimited
            }
            guard http.statusCode == 200 else {
                throw ModelManagerError.httpError(http.statusCode)
            }

            let items = try JSONDecoder().decode([GitHubContentItem].self, from: modelsData)
            var parsedModels: [RemoteTinyASRModel] = []
            var foundVAD: RemoteTinyASRModel?

            for item in items {
                guard let urlStr = item.download_url,
                      let parsedURL = URL(string: urlStr),
                      Self.isAllowedDownloadURL(parsedURL),
                      Self.isValidShaHex(item.sha) else {
                    continue
                }
                if item.name == "silero_vad.onnx.gz" {
                    foundVAD = RemoteTinyASRModel(
                        id: "silero_vad",
                        fileName: "silero_vad.onnx.gz",
                        unpackedName: "silero_vad.onnx",
                        sizeBytes: item.size ?? 0,
                        sha: item.sha,
                        downloadURL: urlStr
                    )
                } else if item.name.hasSuffix(".tzf.gz") {
                    let id = String(item.name.dropLast(".tzf.gz".count))
                    guard Self.isValidModelID(id) else { continue }
                    parsedModels.append(RemoteTinyASRModel(
                        id: id,
                        fileName: "\(id).tzf.gz",
                        unpackedName: "\(id).tzf",
                        sizeBytes: item.size ?? 0,
                        sha: item.sha,
                        downloadURL: urlStr
                    ))
                }
            }

            parsedModels.sort { a, b in
                if a.id == "en-ru-uk" { return true }
                if b.id == "en-ru-uk" { return false }
                return a.id < b.id
            }

            self.remoteModels = parsedModels
            self.remoteVAD = foundVAD
            self.engineStatus = nil

            if let (relData, relResp) = try? await relPair,
               let rHttp = relResp as? HTTPURLResponse, rHttp.statusCode == 200,
               let releases = try? JSONDecoder().decode([GitHubReleaseItem].self, from: relData) {
                let candidates: [RemoteAppRelease] = releases.compactMap { item in
                    guard item.draft != true, item.prerelease != true else { return nil }
                    let version: String
                    if item.tag_name.hasPrefix("macos-v") {
                        version = String(item.tag_name.dropFirst("macos-v".count))
                    } else if item.tag_name.hasPrefix("v") {
                        version = String(item.tag_name.dropFirst(1))
                    } else {
                        return nil
                    }
                    guard let htmlParsed = URL(string: item.html_url), Self.isAllowedDownloadURL(htmlParsed) else {
                        return nil
                    }
                    guard let dmgAsset = item.assets?.first(where: { $0.name.hasSuffix(".dmg") }),
                          let dmgParsed = URL(string: dmgAsset.browser_download_url),
                          Self.isAllowedDownloadURL(dmgParsed) else {
                        return nil
                    }
                    return RemoteAppRelease(
                        tag: item.tag_name,
                        version: version,
                        htmlURL: item.html_url,
                        dmgURL: dmgAsset.browser_download_url
                    )
                }
                if let best = candidates.max(by: { a, b in
                    RemoteAppRelease.isNewerVersion(b.version, than: a.version)
                }) {
                    self.latestAppRelease = best
                }
            }

            self.lastCheckedAt = Date()
            saveManifest()

            if let appRel = latestAppRelease, appRel.isUpdateAvailable {
                infoBanner = "Доступна новая версия Govorun v\(appRel.version)!"
            } else if hasModelOrVadUpdate {
                infoBanner = "Найдены обновления моделей в dkaraush/tinyasr!"
            } else {
                infoBanner = "Установлена актуальная версия Говоруна и моделей (\(parsedModels.count) в каталоге, ABI v9)."
            }
        } catch {
            self.lastCheckError = error.localizedDescription
        }
    }

    func downloadAndInstall(model: RemoteTinyASRModel, validateWith engine: TinyASREngine, offlineMode: Bool = false) async throws {
        if offlineMode {
            throw ModelManagerError.invalidResponse
        }
        guard downloadingModelID == nil else { return }
        guard Self.isValidModelID(model.id),
              Self.isValidShaHex(model.sha),
              let finalURL = safePathInsideModelsDirectory(fileName: model.unpackedName) else {
            throw ModelManagerError.invalidModelIdentifier
        }
        guard let url = URL(string: model.downloadURL), Self.isAllowedDownloadURL(url) else {
            throw ModelManagerError.untrustedDownloadURL
        }

        downloadingModelID = model.id
        downloadProgress = 0.05
        lastCheckError = nil
        infoBanner = nil
        defer {
            downloadingModelID = nil
            downloadProgress = 0
        }

        let tmpDir = FileManager.default.temporaryDirectory.appendingPathComponent("Govorun-dl-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: tmpDir, withIntermediateDirectories: true)
        try? FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: tmpDir.path)
        defer { try? FileManager.default.removeItem(at: tmpDir) }

        let gzPath = tmpDir.appendingPathComponent(model.fileName)
        let unpackedPath = tmpDir.appendingPathComponent(model.unpackedName)

        try await downloadFileWithProgress(from: url, to: gzPath, expectedSize: model.sizeBytes)
        downloadProgress = 0.80

        // Verify Git blob SHA-1 matches the exact hash reported by GitHub Contents API
        let expectedSha = model.sha.lowercased()
        let actualSha = try await Task.detached(priority: .userInitiated) {
            try Self.computeGitBlobSHA1(for: gzPath)
        }.value
        guard actualSha == expectedSha else {
            throw ModelManagerError.integrityCheckFailed
        }
        downloadProgress = 0.85

        try await Task.detached(priority: .userInitiated) {
            try Self.gunzipFileWithLimit(from: gzPath, to: unpackedPath, maxBytes: Self.maxUnpackedBytes)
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

        if FileManager.default.fileExists(atPath: finalURL.path) {
            _ = try FileManager.default.replaceItemAt(finalURL, withItemAt: unpackedPath)
        } else {
            try FileManager.default.moveItem(at: unpackedPath, to: finalURL)
        }
        try? FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: finalURL.path)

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
        infoBanner = "Модель «\(model.id)» проверена (SHA OK) и установлена."
    }

    func removeDownloadedModel(modelID: String) {
        guard Self.isValidModelID(modelID),
              let file = safePathInsideModelsDirectory(fileName: "\(modelID).tzf") else {
            return
        }
        try? FileManager.default.removeItem(at: file)
        installedModels.removeValue(forKey: modelID)
        syncBundledDefaults()
        saveManifest()
    }

    private func downloadFileWithProgress(from url: URL, to destination: URL, expectedSize: Int64) async throws {
        var req = URLRequest(url: url)
        req.setValue("Govorun/1.1", forHTTPHeaderField: "User-Agent")
        req.timeoutInterval = 120

        let delegate = SafeDownloadDelegate(
            destination: destination,
            expectedSize: expectedSize,
            maxBytes: Self.maxDownloadBytes
        ) { [weak self] progress in
            Task { @MainActor [weak self] in
                self?.downloadProgress = progress
            }
        }
        let session = URLSession(configuration: .ephemeral, delegate: delegate, delegateQueue: nil)
        defer { session.finishTasksAndInvalidate() }

        try await withTaskCancellationHandler {
            try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<Void, Error>) in
                delegate.start(with: session, request: req, continuation: continuation)
            }
        } onCancel: {
            delegate.cancel()
        }
    }

    private nonisolated static func computeGitBlobSHA1(for fileURL: URL) throws -> String {
        let attrs = try FileManager.default.attributesOfItem(atPath: fileURL.path)
        let size = (attrs[.size] as? NSNumber)?.int64Value ?? 0
        let header = Data("blob \(size)\0".utf8)

        var hasher = Insecure.SHA1()
        hasher.update(data: header)

        let handle = try FileHandle(forReadingFrom: fileURL)
        defer { try? handle.close() }

        while true {
            let chunk = handle.readData(ofLength: 65_536)
            if chunk.isEmpty { break }
            hasher.update(data: chunk)
        }
        let digest = hasher.finalize()
        return digest.map { String(format: "%02x", $0) }.joined()
    }

    private nonisolated static func gunzipFileWithLimit(from gzURL: URL, to destURL: URL, maxBytes: Int64) throws {
        FileManager.default.createFile(atPath: destURL.path, contents: nil, attributes: [.posixPermissions: 0o600])
        let outHandle = try FileHandle(forWritingTo: destURL)
        defer { try? outHandle.close() }

        let pipe = Pipe()
        let proc = Process()
        proc.executableURL = URL(fileURLWithPath: "/usr/bin/gunzip")
        proc.arguments = ["-c", gzURL.path]
        proc.standardOutput = pipe
        try proc.run()

        let readHandle = pipe.fileHandleForReading
        var totalWritten: Int64 = 0
        while true {
            let chunk = readHandle.readData(ofLength: 65_536)
            if chunk.isEmpty { break }
            totalWritten += Int64(chunk.count)
            if totalWritten > maxBytes {
                proc.terminate()
                proc.waitUntilExit()
                throw ModelManagerError.fileTooLarge
            }
            try outHandle.write(contentsOf: chunk)
        }

        proc.waitUntilExit()
        if proc.terminationStatus != 0 {
            throw ModelManagerError.decompressionFailed
        }
    }
}

private final class SafeDownloadDelegate: NSObject, URLSessionDownloadDelegate, URLSessionTaskDelegate, @unchecked Sendable {
    private let destination: URL
    private let expectedSize: Int64
    private let maxBytes: Int64
    private let onProgress: @Sendable (Double) -> Void

    private let lock = NSLock()
    private var continuation: CheckedContinuation<Void, Error>?
    private var task: URLSessionDownloadTask?
    private var lastReportedProgress: Double = 0
    private var overrideError: Error?
    private var didMoveFile = false
    private var isCancelled = false

    init(
        destination: URL,
        expectedSize: Int64,
        maxBytes: Int64,
        onProgress: @escaping @Sendable (Double) -> Void
    ) {
        self.destination = destination
        self.expectedSize = expectedSize
        self.maxBytes = maxBytes
        self.onProgress = onProgress
    }

    func start(with session: URLSession, request: URLRequest, continuation: CheckedContinuation<Void, Error>) {
        lock.lock()
        if isCancelled {
            lock.unlock()
            continuation.resume(throwing: CancellationError())
            return
        }
        self.continuation = continuation
        let downloadTask = session.downloadTask(with: request)
        self.task = downloadTask
        lock.unlock()
        downloadTask.resume()
    }

    func cancel() {
        lock.lock()
        isCancelled = true
        let activeTask = task
        lock.unlock()
        activeTask?.cancel()
    }

    private func setOverrideErrorAndCancel(_ error: Error, for task: URLSessionTask) {
        lock.lock()
        if overrideError == nil {
            overrideError = error
        }
        lock.unlock()
        task.cancel()
    }

    func urlSession(
        _ session: URLSession,
        task: URLSessionTask,
        willPerformHTTPRedirection response: HTTPURLResponse,
        newRequest request: URLRequest,
        completionHandler: @escaping (URLRequest?) -> Void
    ) {
        guard let url = request.url, ModelManager.isAllowedDownloadURL(url) else {
            setOverrideErrorAndCancel(ModelManagerError.untrustedDownloadURL, for: task)
            completionHandler(nil)
            return
        }
        completionHandler(request)
    }

    func urlSession(
        _ session: URLSession,
        downloadTask: URLSessionDownloadTask,
        didWriteData bytesWritten: Int64,
        totalBytesWritten: Int64,
        totalBytesExpectedToWrite: Int64
    ) {
        if totalBytesWritten > maxBytes || (totalBytesExpectedToWrite > 0 && totalBytesExpectedToWrite > maxBytes) {
            setOverrideErrorAndCancel(ModelManagerError.fileTooLarge, for: downloadTask)
            return
        }
        let total = totalBytesExpectedToWrite > 0 ? totalBytesExpectedToWrite : max(expectedSize, 1)
        let progress = min(0.78, Double(totalBytesWritten) / Double(total) * 0.78)
        lock.lock()
        let shouldReport = (progress - lastReportedProgress) >= 0.02
        if shouldReport {
            lastReportedProgress = progress
        }
        lock.unlock()
        if shouldReport {
            onProgress(progress)
        }
    }

    func urlSession(
        _ session: URLSession,
        downloadTask: URLSessionDownloadTask,
        didFinishDownloadingTo location: URL
    ) {
        guard let http = downloadTask.response as? HTTPURLResponse else {
            lock.lock(); overrideError = ModelManagerError.invalidResponse; lock.unlock()
            return
        }
        guard (200..<300).contains(http.statusCode) else {
            lock.lock(); overrideError = ModelManagerError.httpError(http.statusCode); lock.unlock()
            return
        }
        guard let finalURL = http.url, ModelManager.isAllowedDownloadURL(finalURL) else {
            lock.lock(); overrideError = ModelManagerError.untrustedDownloadURL; lock.unlock()
            return
        }

        do {
            let attrs = try FileManager.default.attributesOfItem(atPath: location.path)
            let size = (attrs[.size] as? NSNumber)?.int64Value ?? 0
            if size > maxBytes {
                lock.lock(); overrideError = ModelManagerError.fileTooLarge; lock.unlock()
                return
            }
            if FileManager.default.fileExists(atPath: destination.path) {
                try FileManager.default.removeItem(at: destination)
            }
            try FileManager.default.moveItem(at: location, to: destination)
            try? FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: destination.path)
            lock.lock(); didMoveFile = true; lock.unlock()
        } catch {
            lock.lock(); overrideError = error; lock.unlock()
        }
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        lock.lock()
        let cont = continuation
        continuation = nil
        let customErr = overrideError
        let moved = didMoveFile
        lock.unlock()

        guard let cont else { return }
        if let customErr {
            cont.resume(throwing: customErr)
        } else if let error {
            cont.resume(throwing: error)
        } else if moved {
            cont.resume()
        } else {
            cont.resume(throwing: ModelManagerError.invalidResponse)
        }
    }
}
