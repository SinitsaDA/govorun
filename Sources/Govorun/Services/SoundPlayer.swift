import AppKit
import CoreAudio
import Foundation

final class SoundPlayer {
    private var didMuteOutput = false
    private var mutedDeviceID: AudioDeviceID = 0

    func playStart() {
        if let sound = NSSound(named: NSSound.Name("Tink")) {
            sound.volume = 0.35
            sound.play()
        }
    }

    func playStop() {
        if let sound = NSSound(named: NSSound.Name("Pop")) {
            sound.volume = 0.35
            sound.play()
        }
    }

    func playCancel() {
        if let sound = NSSound(named: NSSound.Name("Funk")) {
            sound.volume = 0.25
            sound.play()
        }
    }

    func playError() {
        if let sound = NSSound(named: NSSound.Name("Basso")) {
            sound.volume = 0.35
            sound.play()
        }
    }

    func muteOutputIfNeeded() {
        guard !didMuteOutput, let devID = defaultOutputDeviceID() else { return }
        guard let alreadyMuted = getMute(deviceID: devID), !alreadyMuted else { return }
        if setMute(deviceID: devID, muted: true) {
            didMuteOutput = true
            mutedDeviceID = devID
        }
    }

    func restoreOutputMuteIfNeeded() {
        guard didMuteOutput else { return }
        _ = setMute(deviceID: mutedDeviceID, muted: false)
        didMuteOutput = false
        mutedDeviceID = 0
    }

    private func defaultOutputDeviceID() -> AudioDeviceID? {
        var address = AudioObjectPropertyAddress(
            mSelector: kAudioHardwarePropertyDefaultOutputDevice,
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

    private func getMute(deviceID: AudioDeviceID) -> Bool? {
        var address = AudioObjectPropertyAddress(
            mSelector: kAudioDevicePropertyMute,
            mScope: kAudioDevicePropertyScopeOutput,
            mElement: kAudioObjectPropertyElementMain
        )
        guard AudioObjectHasProperty(deviceID, &address) else { return nil }
        var muted: UInt32 = 0
        var size = UInt32(MemoryLayout<UInt32>.size)
        guard AudioObjectGetPropertyData(deviceID, &address, 0, nil, &size, &muted) == noErr else {
            return nil
        }
        return muted != 0
    }

    private func setMute(deviceID: AudioDeviceID, muted: Bool) -> Bool {
        var address = AudioObjectPropertyAddress(
            mSelector: kAudioDevicePropertyMute,
            mScope: kAudioDevicePropertyScopeOutput,
            mElement: kAudioObjectPropertyElementMain
        )
        var isSettable: DarwinBoolean = false
        guard AudioObjectIsPropertySettable(deviceID, &address, &isSettable) == noErr, isSettable.boolValue else {
            return false
        }
        var value: UInt32 = muted ? 1 : 0
        let size = UInt32(MemoryLayout<UInt32>.size)
        return AudioObjectSetPropertyData(deviceID, &address, 0, nil, size, &value) == noErr
    }
}
