import CTinyASR
import Foundation

struct TranscriptionResult {
    let text: String
    let detectedLanguage: String
    let elapsedMs: Int
}

enum TinyASRError: LocalizedError {
    case modelsNotFound([String])
    case loadFailed(String)
    case engineNotLoaded

    var errorDescription: String? {
        switch self {
        case .modelsNotFound(let searched):
            return "Не найдены файлы моделей (.tzf и silero_vad.onnx). Проверено:\n\(searched.joined(separator: "\n"))"
        case .loadFailed(let reason):
            return "Ошибка загрузки модели tinyasr: \(reason)"
        case .engineNotLoaded:
            return "Движок tinyasr ещё не загружен"
        }
    }
}

private struct TinyASRWord: Decodable {
    let text: String
    let start: Double?
    let end: Double?
    let join: Bool?
}

final class TinyASREngine: @unchecked Sendable {
    private let queue = DispatchQueue(label: "ru.sinitsada.TinyDictate.asr", qos: .userInitiated)
    private var models: OpaquePointer?
    private(set) var availableLanguages: [String] = []
    private(set) var performanceCores: UInt32 = 1
    private(set) var loadedModelID: String = "en-ru-uk"

    static var libraryVersion: UInt32 {
        tinyasr_version()
    }

    deinit {
        if let m = models {
            tinyasr_free(m)
            models = nil
        }
    }

    func loadModels(modelID: String = "en-ru-uk", asrURL: URL? = nil, vadURL: URL? = nil) async throws {
        try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<Void, Error>) in
            queue.async { [weak self] in
                guard let self else {
                    continuation.resume(throwing: TinyASRError.engineNotLoaded)
                    return
                }
                do {
                    let resolved: (URL, URL)
                    if let asrURL, let vadURL {
                        resolved = (asrURL, vadURL)
                    } else {
                        resolved = try self.resolveDefaultModelURLs(modelID: modelID)
                    }
                    try self.loadModelsSync(modelID: modelID, asrURL: resolved.0, vadURL: resolved.1)
                    continuation.resume()
                } catch {
                    continuation.resume(throwing: error)
                }
            }
        }
    }

    func validatePair(asrURL: URL, vadURL: URL) async throws {
        try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<Void, Error>) in
            queue.async {
                do {
                    let ptr = try Self.loadRaw(asrURL: asrURL, vadURL: vadURL)
                    tinyasr_free(ptr)
                    continuation.resume()
                } catch {
                    continuation.resume(throwing: error)
                }
            }
        }
    }

    private static func loadRaw(asrURL: URL, vadURL: URL) throws -> OpaquePointer {
        let asrData = try Data(contentsOf: asrURL, options: .mappedIfSafe)
        let vadData = try Data(contentsOf: vadURL, options: .mappedIfSafe)

        var errBuf = [CChar](repeating: 0, count: 512)
        let loaded: OpaquePointer? = asrData.withUnsafeBytes { asrRaw in
            vadData.withUnsafeBytes { vadRaw in
                guard let asrPtr = asrRaw.bindMemory(to: UInt8.self).baseAddress,
                      let vadPtr = vadRaw.bindMemory(to: UInt8.self).baseAddress else {
                    return nil
                }
                return tinyasr_load(asrPtr, asrData.count, vadPtr, vadData.count, &errBuf, errBuf.count)
            }
        }

        guard let loaded else {
            let reason = String(cString: errBuf)
            throw TinyASRError.loadFailed(reason.isEmpty ? "неизвестная ошибка" : reason)
        }
        return loaded
    }

    private func loadModelsSync(modelID: String, asrURL: URL, vadURL: URL) throws {
        let loaded = try Self.loadRaw(asrURL: asrURL, vadURL: vadURL)

        if let old = self.models {
            tinyasr_free(old)
        }
        self.models = loaded
        self.loadedModelID = modelID
        self.performanceCores = tinyasr_enable_gcd(loaded)

        let count = tinyasr_lang_count(loaded)
        var langs: [String] = []
        for i in 0..<count {
            if let cstr = tinyasr_lang(loaded, i) {
                langs.append(String(cString: cstr))
            }
        }
        self.availableLanguages = langs
    }

    private func resolveDefaultModelURLs(modelID: String) throws -> (URL, URL) {
        let fm = FileManager.default
        var candidates: [URL] = []

        // Prefer downloaded/updated models in Application Support first!
        if let appSupport = fm.urls(for: .applicationSupportDirectory, in: .userDomainMask).first {
            candidates.append(appSupport.appendingPathComponent("TinyDictate/Models", isDirectory: true))
        }
        if let resURL = Bundle.main.resourceURL {
            candidates.append(resURL.appendingPathComponent("Models", isDirectory: true))
            candidates.append(resURL)
        }
        let execDir = URL(fileURLWithPath: CommandLine.arguments[0]).deletingLastPathComponent()
        candidates.append(execDir.appendingPathComponent("Models", isDirectory: true))
        let cwd = URL(fileURLWithPath: fm.currentDirectoryPath)
        candidates.append(cwd.appendingPathComponent("vendor/models", isDirectory: true))
        let homeDev = fm.homeDirectoryForCurrentUser.appendingPathComponent("Developer/tiny-dictate/vendor/models", isDirectory: true)
        candidates.append(homeDev)

        let asrName = "\(modelID).tzf"
        var foundASR: URL?
        var foundVAD: URL?

        for dir in candidates {
            if foundASR == nil {
                let asr = dir.appendingPathComponent(asrName)
                if fm.fileExists(atPath: asr.path) { foundASR = asr }
            }
            if foundVAD == nil {
                let vad = dir.appendingPathComponent("silero_vad.onnx")
                if fm.fileExists(atPath: vad.path) { foundVAD = vad }
            }
            if let foundASR, let foundVAD {
                return (foundASR, foundVAD)
            }
        }

        throw TinyASRError.modelsNotFound(candidates.map(\.path))
    }

    func transcribe(samples: [Float], languages: String, beamWidth: UInt32 = 4) async throws -> TranscriptionResult {
        try await withCheckedThrowingContinuation { continuation in
            queue.async { [weak self] in
                guard let self, let models = self.models else {
                    continuation.resume(throwing: TinyASRError.engineNotLoaded)
                    return
                }

                let startTime = CFAbsoluteTimeGetCurrent()
                guard !samples.isEmpty else {
                    continuation.resume(returning: TranscriptionResult(text: "", detectedLanguage: languages, elapsedMs: 0))
                    return
                }

                let fileHandle: OpaquePointer? = samples.withUnsafeBufferPointer { buf in
                    languages.withCString { langsCStr in
                        tinyasr_file_new(models, buf.baseAddress, buf.count, langsCStr, beamWidth)
                    }
                }

                guard let fileHandle else {
                    continuation.resume(returning: TranscriptionResult(text: "", detectedLanguage: languages, elapsedMs: 0))
                    return
                }
                defer { tinyasr_file_free(fileHandle) }

                let decoder = JSONDecoder()
                var allWords: [TinyASRWord] = []

                while let jsonPtr = tinyasr_file_next(fileHandle) {
                    let jsonStr = String(cString: jsonPtr)
                    if let data = jsonStr.data(using: .utf8),
                       let piece = try? decoder.decode([TinyASRWord].self, from: data) {
                        allWords.append(contentsOf: piece)
                    }
                }

                var detectedLang = languages
                if let langPtr = tinyasr_file_lang(fileHandle) {
                    detectedLang = String(cString: langPtr)
                }

                var output = ""
                for w in allWords {
                    if !output.isEmpty && w.join != true {
                        output.append(" ")
                    }
                    output.append(w.text)
                }

                let elapsedMs = Int((CFAbsoluteTimeGetCurrent() - startTime) * 1000.0)
                let cleaned = output.trimmingCharacters(in: .whitespacesAndNewlines)
                continuation.resume(returning: TranscriptionResult(
                    text: cleaned,
                    detectedLanguage: detectedLang,
                    elapsedMs: elapsedMs
                ))
            }
        }
    }
}
