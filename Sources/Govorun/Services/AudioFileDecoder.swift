import AVFoundation
import CoreMedia
import Foundation

enum AudioFileDecoderError: LocalizedError {
    case noAudioTrack
    case readerInitFailed(String)
    case readFailed(String)
    case emptyAudio

    var errorDescription: String? {
        switch self {
        case .noAudioTrack:
            return "В выбранном файле не найдена звуковая дорожка."
        case .readerInitFailed(let msg):
            return "Не удалось открыть аудиофайл: \(msg)"
        case .readFailed(let msg):
            return "Ошибка чтения аудиофайла: \(msg)"
        case .emptyAudio:
            return "Файл не содержит аудиоданных."
        }
    }
}

/// Decodes local audio/video files (.mp3, .m4a, .wav, .aac, .caf, .flac, .mp4, .mov)
/// directly to 16 kHz mono Float32 PCM using macOS native AVFoundation.
enum AudioFileDecoder {
    static let targetSampleRate: Double = 16_000.0
    static let maxSamples: Int = 16_000 * 60 * 60 // 60 min safety cap

    static func decodeTo16kMono(url: URL) async throws -> (samples: [Float], durationSec: Double) {
        let asset = AVURLAsset(url: url)
        let tracks = try await asset.loadTracks(withMediaType: .audio)
        guard let audioTrack = tracks.first else {
            throw AudioFileDecoderError.noAudioTrack
        }

        let reader: AVAssetReader
        do {
            reader = try AVAssetReader(asset: asset)
        } catch {
            throw AudioFileDecoderError.readerInitFailed(error.localizedDescription)
        }

        let outputSettings: [String: Any] = [
            AVFormatIDKey: kAudioFormatLinearPCM,
            AVSampleRateKey: targetSampleRate,
            AVNumberOfChannelsKey: 1,
            AVLinearPCMBitDepthKey: 32,
            AVLinearPCMIsFloatKey: true,
            AVLinearPCMIsBigEndianKey: false,
            AVLinearPCMIsNonInterleaved: false
        ]

        let output = AVAssetReaderTrackOutput(track: audioTrack, outputSettings: outputSettings)
        output.alwaysCopiesSampleData = false
        guard reader.canAdd(output) else {
            throw AudioFileDecoderError.readerInitFailed("Неподдерживаемый формат аудиопотока")
        }
        reader.add(output)

        guard reader.startReading() else {
            let reason = reader.error?.localizedDescription ?? "неизвестная ошибка"
            throw AudioFileDecoderError.readerInitFailed(reason)
        }

        var pcm: [Float] = []
        pcm.reserveCapacity(16_000 * 60)

        while reader.status == .reading {
            guard let sampleBuffer = output.copyNextSampleBuffer() else { break }
            if let blockBuffer = CMSampleBufferGetDataBuffer(sampleBuffer) {
                let length = CMBlockBufferGetDataLength(blockBuffer)
                let floatCount = length / MemoryLayout<Float>.size
                if floatCount > 0 {
                    var chunk = [Float](repeating: 0, count: floatCount)
                    chunk.withUnsafeMutableBytes { rawBuf in
                        if let base = rawBuf.baseAddress {
                            _ = CMBlockBufferCopyDataBytes(blockBuffer, atOffset: 0, dataLength: length, destination: base)
                        }
                    }
                    let remaining = maxSamples - pcm.count
                    if remaining > 0 {
                        if chunk.count <= remaining {
                            pcm.append(contentsOf: chunk)
                        } else {
                            pcm.append(contentsOf: chunk.prefix(remaining))
                        }
                    }
                }
            }
            CMSampleBufferInvalidate(sampleBuffer)
            if pcm.count >= maxSamples {
                reader.cancelReading()
                break
            }
        }

        if reader.status == .failed {
            throw AudioFileDecoderError.readFailed(reader.error?.localizedDescription ?? "сбой декодирования")
        }
        guard !pcm.isEmpty else {
            throw AudioFileDecoderError.emptyAudio
        }
        let durationSec = Double(pcm.count) / targetSampleRate
        return (pcm, durationSec)
    }
}
