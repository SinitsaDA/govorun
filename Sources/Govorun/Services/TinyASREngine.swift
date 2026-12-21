import CTinyASR
import Foundation

struct TranscriptionResult {
    let text: String
    let detectedLanguage: String
    let elapsedMs: Int
    let words: [TimedWord]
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

private struct TinyASREvent: Decodable {
    let type: String
    let words: [TinyASRWord]?
    let open: [TinyASRWord]?
    let tail: [TinyASRWord]?
    let lang: String?
}

final class TinyASREngine: @unchecked Sendable {
    private let queue = DispatchQueue(label: "ru.sinitsada.Govorun.asr", qos: .userInitiated)
    private var models: OpaquePointer?
    private var liveSession: OpaquePointer?
    private var liveCommitted: [TinyASRWord] = []
    private var livePartial: [TinyASRWord] = []
    private var liveStartedAt: CFAbsoluteTime = 0
    private var liveLangs: String = ""
    private(set) var availableLanguages: [String] = []
    private(set) var performanceCores: UInt32 = 1
    private(set) var loadedModelID: String = "en-ru-uk"

    static var libraryVersion: UInt32 {
        tinyasr_version()
    }

    deinit {
        if let s = liveSession {
            tinyasr_session_free(s)
            liveSession = nil
        }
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

        // Prefer downloaded/updated models in Application Support first, then bundled app resources
        if let appSupport = fm.urls(for: .applicationSupportDirectory, in: .userDomainMask).first {
            candidates.append(appSupport.appendingPathComponent("Govorun/Models", isDirectory: true))
        }
        if let resURL = Bundle.main.resourceURL {
            candidates.append(resURL.appendingPathComponent("Models", isDirectory: true))
            candidates.append(resURL)
        }
        #if DEBUG
        let cwd = URL(fileURLWithPath: fm.currentDirectoryPath)
        candidates.append(cwd.appendingPathComponent("vendor/models", isDirectory: true))
        #endif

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

    private static func toTimedWords(_ words: [TinyASRWord]) -> [TimedWord] {
        words.map { w in
            TimedWord(
                text: w.text,
                start: w.start ?? 0.0,
                end: w.end ?? (w.start ?? 0.0),
                join: w.join == true
            )
        }
    }

    private static func joinWords(_ words: [TinyASRWord]) -> String {
        var output = ""
        for w in words {
            if !output.isEmpty && w.join != true {
                output.append(" ")
            }
            output.append(w.text)
        }
        return output.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    private func applySessionEvents(jsonPtr: UnsafePointer<CChar>?) {
        guard let jsonPtr else { return }
        let jsonStr = String(cString: jsonPtr)
        guard let data = jsonStr.data(using: .utf8),
              let events = try? JSONDecoder().decode([TinyASREvent].self, from: data) else {
            return
        }
        for ev in events {
            switch ev.type {
            case "commit":
                if let words = ev.words {
                    liveCommitted.append(contentsOf: words)
                }
            case "replace":
                if let words = ev.words {
                    liveCommitted = words
                }
            case "partial":
                var combined: [TinyASRWord] = []
                if let open = ev.open { combined.append(contentsOf: open) }
                if let tail = ev.tail { combined.append(contentsOf: tail) }
                livePartial = combined
            default:
                break
            }
        }
    }

    private func currentLiveText() -> String {
        var combined = liveCommitted
        combined.append(contentsOf: livePartial)
        return Self.joinWords(combined)
    }

    func startLiveSession(languages: String, beamWidth: UInt32 = 4) async throws {
        try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<Void, Error>) in
            queue.async { [weak self] in
                guard let self, let models = self.models else {
                    continuation.resume(throwing: TinyASRError.engineNotLoaded)
                    return
                }
                if let old = self.liveSession {
                    tinyasr_session_free(old)
                    self.liveSession = nil
                }
                self.liveCommitted.removeAll(keepingCapacity: true)
                self.livePartial.removeAll(keepingCapacity: true)
                self.liveStartedAt = CFAbsoluteTimeGetCurrent()
                self.liveLangs = languages

                let session: OpaquePointer? = languages.withCString { langsCStr in
                    tinyasr_session_new(models, langsCStr, nil, nil, beamWidth, 0)
                }
                guard let session else {
                    continuation.resume(throwing: TinyASRError.engineNotLoaded)
                    return
                }
                self.liveSession = session
                continuation.resume()
            }
        }
    }

    func pushLiveChunk(_ samples: [Float]) async -> String {
        guard !samples.isEmpty else { return "" }
        return await withCheckedContinuation { continuation in
            queue.async { [weak self] in
                guard let self, let session = self.liveSession else {
                    continuation.resume(returning: "")
                    return
                }
                let ptr: UnsafePointer<CChar>? = samples.withUnsafeBufferPointer { buf in
                    tinyasr_session_push(session, buf.baseAddress, buf.count)
                }
                self.applySessionEvents(jsonPtr: ptr)
                continuation.resume(returning: self.currentLiveText())
            }
        }
    }

    func finishLiveSession(tailSamples: [Float]) async throws -> TranscriptionResult {
        try await withCheckedThrowingContinuation { continuation in
            queue.async { [weak self] in
                guard let self, let session = self.liveSession else {
                    continuation.resume(throwing: TinyASRError.engineNotLoaded)
                    return
                }
                let finishStart = CFAbsoluteTimeGetCurrent()
                if !tailSamples.isEmpty {
                    let pushPtr: UnsafePointer<CChar>? = tailSamples.withUnsafeBufferPointer { buf in
                        tinyasr_session_push(session, buf.baseAddress, buf.count)
                    }
                    self.applySessionEvents(jsonPtr: pushPtr)
                }
                let finPtr = tinyasr_session_finish(session)
                self.applySessionEvents(jsonPtr: finPtr)

                var detectedLang = self.liveLangs
                if let langPtr = tinyasr_session_lang(session) {
                    detectedLang = String(cString: langPtr)
                }

                let text = Self.joinWords(self.liveCommitted)
                let timed = Self.toTimedWords(self.liveCommitted)
                tinyasr_session_free(session)
                self.liveSession = nil
                self.liveCommitted.removeAll(keepingCapacity: false)
                self.livePartial.removeAll(keepingCapacity: false)

                let elapsedMs = Int((CFAbsoluteTimeGetCurrent() - finishStart) * 1000.0)
                continuation.resume(returning: TranscriptionResult(
                    text: text,
                    detectedLanguage: detectedLang,
                    elapsedMs: elapsedMs,
                    words: timed
                ))
            }
        }
    }

    func cancelLiveSession() {
        queue.async { [weak self] in
            guard let self else { return }
            if let s = self.liveSession {
                tinyasr_session_free(s)
                self.liveSession = nil
            }
            self.liveCommitted.removeAll(keepingCapacity: false)
            self.livePartial.removeAll(keepingCapacity: false)
        }
    }

    func transcribe(
        samples: [Float],
        languages: String,
        beamWidth: UInt32 = 4,
        onProgress: (@Sendable (Float) -> Void)? = nil
    ) async throws -> TranscriptionResult {
        try await withCheckedThrowingContinuation { continuation in
            queue.async { [weak self] in
                guard let self, let models = self.models else {
                    continuation.resume(throwing: TinyASRError.engineNotLoaded)
                    return
                }

                let startTime = CFAbsoluteTimeGetCurrent()
                guard !samples.isEmpty else {
                    continuation.resume(returning: TranscriptionResult(text: "", detectedLanguage: languages, elapsedMs: 0, words: []))
                    return
                }

                let fileHandle: OpaquePointer? = languages.withCString { langsCStr in
                    tinyasr_file_new(models, langsCStr, beamWidth)
                }

                guard let fileHandle else {
                    continuation.resume(returning: TranscriptionResult(text: "", detectedLanguage: languages, elapsedMs: 0, words: []))
                    return
                }
                defer { tinyasr_file_free(fileHandle) }

                let totalSamples = samples.count
                let totalSec = max(Float(0.1), Float(totalSamples) / Float(16_000.0))
                let chunkSize = 16_000 * 10 // 10 s chunks (bounded RAM even on hour-long files)
                let decoder = JSONDecoder()
                var allWords: [TinyASRWord] = []

                let drainReady: (Int) -> Void = { pushedSamples in
                    while let jsonPtr = tinyasr_file_next(fileHandle) {
                        let jsonStr = String(cString: jsonPtr)
                        if let data = jsonStr.data(using: .utf8),
                           let piece = try? decoder.decode([TinyASRWord].self, from: data) {
                            allWords.append(contentsOf: piece)
                        }
                        if let onProgress {
                            let posSec = tinyasr_file_position(fileHandle)
                            let p: Float
                            if posSec >= 0 {
                                p = posSec / totalSec
                            } else {
                                p = Float(pushedSamples) / Float(max(1, totalSamples))
                            }
                            onProgress(min(Float(0.99), max(Float(0.0), p)))
                        }
                    }
                }

                samples.withUnsafeBufferPointer { buf in
                    guard let base = buf.baseAddress else { return }
                    var offset = 0
                    while offset < totalSamples {
                        let count = min(chunkSize, totalSamples - offset)
                        tinyasr_file_push(fileHandle, base.advanced(by: offset), count)
                        offset += count
                        drainReady(offset)
                    }
                }
                tinyasr_file_finish(fileHandle)
                drainReady(totalSamples)
                onProgress?(1.0)

                var detectedLang = languages
                if let langPtr = tinyasr_file_lang(fileHandle) {
                    detectedLang = String(cString: langPtr)
                }

                let cleaned = Self.joinWords(allWords)
                let timed = Self.toTimedWords(allWords)
                let elapsedMs = Int((CFAbsoluteTimeGetCurrent() - startTime) * 1000.0)
                continuation.resume(returning: TranscriptionResult(
                    text: cleaned,
                    detectedLanguage: detectedLang,
                    elapsedMs: elapsedMs,
                    words: timed
                ))
            }
        }
    }
}
