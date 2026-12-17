import AVFoundation
import AudioToolbox
import CoreAudio
import Foundation

struct AudioInputDevice: Identifiable, Equatable, Hashable {
    let id: AudioDeviceID
    let uid: String
    let name: String
    let isBluetooth: Bool
    let isBuiltIn: Bool
}

enum AudioRecorderError: LocalizedError {
    case converterCreationFailed
    case noInputAvailable

    var errorDescription: String? {
        switch self {
        case .converterCreationFailed:
            return "Не удалось настроить преобразование аудио в 16 кГц"
        case .noInputAvailable:
            return "Микрофон недоступен или имеет нулевую частоту дискретизации"
        }
    }
}

final class AudioRecorder {
    private var engine: AVAudioEngine?
    private let lock = NSLock()
    private var pcmBuffer: [Float] = []
    private var isRecordingFlag = false
    private var levelHandler: ((Float) -> Void)?
    private var smoothedLevel: Float = 0

    static func listInputDevices() -> [AudioInputDevice] {
        var propertyAddress = AudioObjectPropertyAddress(
            mSelector: kAudioHardwarePropertyDevices,
            mScope: kAudioObjectPropertyScopeGlobal,
            mElement: kAudioObjectPropertyElementMain
        )

        var dataSize: UInt32 = 0
        guard AudioObjectGetPropertyDataSize(
            AudioObjectID(kAudioObjectSystemObject),
            &propertyAddress,
            0,
            nil,
            &dataSize
        ) == noErr, dataSize > 0 else {
            return []
        }

        let count = Int(dataSize) / MemoryLayout<AudioDeviceID>.size
        var deviceIDs = [AudioDeviceID](repeating: 0, count: count)
        guard AudioObjectGetPropertyData(
            AudioObjectID(kAudioObjectSystemObject),
            &propertyAddress,
            0,
            nil,
            &dataSize,
            &deviceIDs
        ) == noErr else {
            return []
        }

        var result: [AudioInputDevice] = []
        for devID in deviceIDs {
            guard hasInputChannels(deviceID: devID) else { continue }
            guard let uid = getStringProperty(deviceID: devID, selector: kAudioDevicePropertyDeviceUID),
                  let name = getStringProperty(deviceID: devID, selector: kAudioObjectPropertyName) else {
                continue
            }
            let transport = getTransportType(deviceID: devID)
            let isBT = (transport == kAudioDeviceTransportTypeBluetooth || transport == kAudioDeviceTransportTypeBluetoothLE)
            let isBuiltIn = (transport == kAudioDeviceTransportTypeBuiltIn)
            result.append(AudioInputDevice(id: devID, uid: uid, name: name, isBluetooth: isBT, isBuiltIn: isBuiltIn))
        }
        return result
    }

    static func defaultInputDeviceID() -> AudioDeviceID? {
        var address = AudioObjectPropertyAddress(
            mSelector: kAudioHardwarePropertyDefaultInputDevice,
            mScope: kAudioObjectPropertyScopeGlobal,
            mElement: kAudioObjectPropertyElementMain
        )
        var devID: AudioDeviceID = 0
        var size = UInt32(MemoryLayout<AudioDeviceID>.size)
        guard AudioObjectGetPropertyData(
            AudioObjectID(kAudioObjectSystemObject),
            &address,
            0,
            nil,
            &size,
            &devID
        ) == noErr, devID != kAudioObjectUnknown else {
            return nil
        }
        return devID
    }

    private static func hasInputChannels(deviceID: AudioDeviceID) -> Bool {
        var address = AudioObjectPropertyAddress(
            mSelector: kAudioDevicePropertyStreamConfiguration,
            mScope: kAudioDevicePropertyScopeInput,
            mElement: kAudioObjectPropertyElementMain
        )
        var dataSize: UInt32 = 0
        guard AudioObjectGetPropertyDataSize(deviceID, &address, 0, nil, &dataSize) == noErr,
              dataSize > 0 else {
            return false
        }
        let rawPtr = UnsafeMutableRawPointer.allocate(byteCount: Int(dataSize), alignment: MemoryLayout<AudioBufferList>.alignment)
        defer { rawPtr.deallocate() }
        guard AudioObjectGetPropertyData(deviceID, &address, 0, nil, &dataSize, rawPtr) == noErr else {
            return false
        }
        let bufferList = UnsafeMutableAudioBufferListPointer(rawPtr.assumingMemoryBound(to: AudioBufferList.self))
        return bufferList.reduce(0) { $0 + Int($1.mNumberChannels) } > 0
    }

    private static func getStringProperty(deviceID: AudioDeviceID, selector: AudioObjectPropertySelector) -> String? {
        var address = AudioObjectPropertyAddress(
            mSelector: selector,
            mScope: kAudioObjectPropertyScopeGlobal,
            mElement: kAudioObjectPropertyElementMain
        )
        var cfStr: Unmanaged<CFString>?
        var size = UInt32(MemoryLayout<Unmanaged<CFString>?>.size)
        let status = AudioObjectGetPropertyData(deviceID, &address, 0, nil, &size, &cfStr)
        guard status == noErr, let cfStr else { return nil }
        return cfStr.takeRetainedValue() as String
    }

    private static func getTransportType(deviceID: AudioDeviceID) -> UInt32 {
        var address = AudioObjectPropertyAddress(
            mSelector: kAudioDevicePropertyTransportType,
            mScope: kAudioObjectPropertyScopeGlobal,
            mElement: kAudioObjectPropertyElementMain
        )
        var transport: UInt32 = 0
        var size = UInt32(MemoryLayout<UInt32>.size)
        AudioObjectGetPropertyData(deviceID, &address, 0, nil, &size, &transport)
        return transport
    }

    private func resolveDeviceID(preferredUID: String, avoidBluetooth: Bool) -> AudioDeviceID? {
        let devices = Self.listInputDevices()
        if !preferredUID.isEmpty, let matched = devices.first(where: { $0.uid == preferredUID }) {
            return matched.id
        }

        if avoidBluetooth, let defID = Self.defaultInputDeviceID() {
            let transport = Self.getTransportType(deviceID: defID)
            if transport == kAudioDeviceTransportTypeBluetooth || transport == kAudioDeviceTransportTypeBluetoothLE {
                if let builtIn = devices.first(where: { $0.isBuiltIn }) {
                    return builtIn.id
                }
                if let nonBT = devices.first(where: { !$0.isBluetooth }) {
                    return nonBT.id
                }
            }
        }
        return nil
    }

    func start(preferredMicUID: String, avoidBluetooth: Bool, onLevel: @escaping (Float) -> Void) throws {
        stopAndDiscard()

        let engine = AVAudioEngine()
        let inputNode = engine.inputNode

        if let targetDevID = resolveDeviceID(preferredUID: preferredMicUID, avoidBluetooth: avoidBluetooth),
           let audioUnit = inputNode.audioUnit {
            var devID = targetDevID
            AudioUnitSetProperty(
                audioUnit,
                kAudioOutputUnitProperty_CurrentDevice,
                kAudioUnitScope_Global,
                0,
                &devID,
                UInt32(MemoryLayout<AudioDeviceID>.size)
            )
        }

        let inputFormat = inputNode.outputFormat(forBus: 0)
        guard inputFormat.sampleRate > 0, inputFormat.channelCount > 0 else {
            throw AudioRecorderError.noInputAvailable
        }

        guard let targetFormat = AVAudioFormat(
            commonFormat: .pcmFormatFloat32,
            sampleRate: 16_000,
            channels: 1,
            interleaved: false
        ), let converter = AVAudioConverter(from: inputFormat, to: targetFormat) else {
            throw AudioRecorderError.converterCreationFailed
        }

        lock.lock()
        pcmBuffer.removeAll(keepingCapacity: true)
        pcmBuffer.reserveCapacity(16_000 * 30)
        smoothedLevel = 0
        isRecordingFlag = true
        levelHandler = onLevel
        lock.unlock()

        let ratio = targetFormat.sampleRate / inputFormat.sampleRate

        inputNode.installTap(onBus: 0, bufferSize: 2048, format: inputFormat) { [weak self] buffer, _ in
            guard let self else { return }
            let estimatedOutFrames = AVAudioFrameCount(ceil(Double(buffer.frameLength) * ratio)) + 64
            guard let outBuffer = AVAudioPCMBuffer(pcmFormat: targetFormat, frameCapacity: estimatedOutFrames) else {
                return
            }

            var provided = false
            var convError: NSError?
            let status = converter.convert(to: outBuffer, error: &convError) { _, outStatus in
                if provided {
                    outStatus.pointee = .noDataNow
                    return nil
                }
                provided = true
                outStatus.pointee = .haveData
                return buffer
            }

            guard status != .error, convError == nil,
                  outBuffer.frameLength > 0,
                  let chData = outBuffer.floatChannelData?[0] else {
                return
            }

            let count = Int(outBuffer.frameLength)
            let slice = UnsafeBufferPointer(start: chData, count: count)

            var sumSq: Float = 0
            for s in slice {
                sumSq += s * s
            }
            let rms = sqrt(sumSq / max(Float(count), 1))
            let normalized = min(1.0, max(0.0, rms * 8.5))

            self.lock.lock()
            let active = self.isRecordingFlag
            var callback: ((Float) -> Void)?
            var nextLevel: Float = 0
            if active {
                self.pcmBuffer.append(contentsOf: slice)
                self.smoothedLevel = self.smoothedLevel * 0.55 + normalized * 0.45
                nextLevel = self.smoothedLevel
                callback = self.levelHandler
            }
            self.lock.unlock()

            if active, let callback {
                DispatchQueue.main.async {
                    callback(nextLevel)
                }
            }
        }

        engine.prepare()
        try engine.start()
        self.engine = engine
    }

    func takeNewSamples(from cursor: inout Int) -> [Float] {
        lock.lock()
        defer { lock.unlock() }
        let count = pcmBuffer.count
        guard cursor < count else { return [] }
        let slice = Array(pcmBuffer[cursor..<count])
        cursor = count
        return slice
    }

    func stopAndCollect() -> [Float] {
        if let engine {
            engine.inputNode.removeTap(onBus: 0)
            engine.stop()
            self.engine = nil
        }

        lock.lock()
        isRecordingFlag = false
        levelHandler = nil
        let collected = pcmBuffer
        pcmBuffer.removeAll(keepingCapacity: false)
        lock.unlock()

        return collected
    }

    func stopAndDiscard() {
        _ = stopAndCollect()
    }
}
