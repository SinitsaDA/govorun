import AppKit
import Carbon.HIToolbox
import Foundation

final class HotkeyMonitor {
    var onTriggerDown: (() -> Void)?
    var onTriggerUp: (() -> Void)?
    var onCancel: (() -> Void)?
    var isRecordingProvider: (() -> Bool)?

    private var spec: HotkeySpec = .rightOption
    private var triggerMode: TriggerMode = .hold
    private var isSuspended = false

    private var eventTap: CFMachPort?
    private var runLoopSource: CFRunLoopSource?
    private var fallbackGlobalMonitor: Any?
    private var fallbackLocalMonitor: Any?

    private var isHotkeyHeld = false
    private var modifierPressedAt: TimeInterval = 0

    var isUsingEventTap: Bool {
        eventTap != nil
    }

    func configure(spec: HotkeySpec, mode: TriggerMode) {
        self.spec = spec
        self.triggerMode = mode
        self.isHotkeyHeld = false
    }

    func setSuspended(_ suspended: Bool) {
        self.isSuspended = suspended
        if suspended {
            isHotkeyHeld = false
        }
    }

    func start() {
        stop()

        let mask: CGEventMask =
            (1 << CGEventType.flagsChanged.rawValue) |
            (1 << CGEventType.keyDown.rawValue) |
            (1 << CGEventType.keyUp.rawValue)

        let refcon = Unmanaged.passUnretained(self).toOpaque()
        if let tap = CGEvent.tapCreate(
            tap: .cgSessionEventTap,
            place: .headInsertEventTap,
            options: .defaultTap,
            eventsOfInterest: mask,
            callback: { _, type, event, userInfo in
                guard let userInfo else { return Unmanaged.passUnretained(event) }
                let monitor = Unmanaged<HotkeyMonitor>.fromOpaque(userInfo).takeUnretainedValue()
                return monitor.handleCGEvent(type: type, event: event)
            },
            userInfo: refcon
        ) {
            let source = CFMachPortCreateRunLoopSource(kCFAllocatorDefault, tap, 0)
            CFRunLoopAddSource(CFRunLoopGetMain(), source, .commonModes)
            CGEvent.tapEnable(tap: tap, enable: true)
            self.eventTap = tap
            self.runLoopSource = source
            return
        }

        // Fallback when Accessibility permission is not yet granted
        fallbackGlobalMonitor = NSEvent.addGlobalMonitorForEvents(matching: [.flagsChanged, .keyDown, .keyUp]) { [weak self] event in
            self?.handleNSEvent(event)
        }
        fallbackLocalMonitor = NSEvent.addLocalMonitorForEvents(matching: [.flagsChanged, .keyDown, .keyUp]) { [weak self] event in
            self?.handleNSEvent(event)
            return event
        }
    }

    func stop() {
        if let tap = eventTap {
            CGEvent.tapEnable(tap: tap, enable: false)
            if let source = runLoopSource {
                CFRunLoopRemoveSource(CFRunLoopGetMain(), source, .commonModes)
            }
            eventTap = nil
            runLoopSource = nil
        }
        if let g = fallbackGlobalMonitor {
            NSEvent.removeMonitor(g)
            fallbackGlobalMonitor = nil
        }
        if let l = fallbackLocalMonitor {
            NSEvent.removeMonitor(l)
            fallbackLocalMonitor = nil
        }
        isHotkeyHeld = false
    }

    deinit {
        stop()
    }

    private func handleCGEvent(type: CGEventType, event: CGEvent) -> Unmanaged<CGEvent>? {
        if type == .tapDisabledByTimeout || type == .tapDisabledByUserInput {
            if let tap = eventTap {
                CGEvent.tapEnable(tap: tap, enable: true)
            }
            return Unmanaged.passUnretained(event)
        }

        if isSuspended {
            return Unmanaged.passUnretained(event)
        }

        let keyCode = UInt16(event.getIntegerValueField(.keyboardEventKeycode))
        let flags = event.flags
        let isRepeat = event.getIntegerValueField(.keyboardEventAutorepeat) != 0
        let isRecording = isRecordingProvider?() ?? false

        if type == .keyDown && keyCode == UInt16(kVK_Escape) && isRecording {
            isHotkeyHeld = false
            DispatchQueue.main.async { [weak self] in
                self?.onCancel?()
            }
            return nil
        }

        switch spec.kind {
        case .modifierOnly:
            if type == .flagsChanged {
                handleModifierEvent(keyCode: keyCode, flags: flags)
            } else if type == .keyDown && isHotkeyHeld && keyCode != spec.keyCode {
                // User used this modifier as part of a normal shortcut (e.g., Option+C)
                let elapsed = CFAbsoluteTimeGetCurrent() - modifierPressedAt
                if elapsed < 0.75 {
                    isHotkeyHeld = false
                    DispatchQueue.main.async { [weak self] in
                        self?.onCancel?()
                    }
                }
            }
            return Unmanaged.passUnretained(event)

        case .keyCombo:
            let relevant = HotkeySpec.relevantModifiers(from: flags)
            if type == .keyDown && !isRepeat && keyCode == spec.keyCode && relevant == spec.cgModifiers {
                isHotkeyHeld = true
                DispatchQueue.main.async { [weak self] in
                    self?.onTriggerDown?()
                }
                return nil
            }
            if type == .keyUp && isHotkeyHeld && keyCode == spec.keyCode {
                isHotkeyHeld = false
                if triggerMode == .hold {
                    DispatchQueue.main.async { [weak self] in
                        self?.onTriggerUp?()
                    }
                }
                return nil
            }
            if type == .flagsChanged && isHotkeyHeld && triggerMode == .hold {
                if !spec.cgModifiers.isEmpty && !relevant.isSuperset(of: spec.cgModifiers) {
                    isHotkeyHeld = false
                    DispatchQueue.main.async { [weak self] in
                        self?.onTriggerUp?()
                    }
                }
            }
            return Unmanaged.passUnretained(event)
        }
    }

    private func handleNSEvent(_ event: NSEvent) {
        guard !isSuspended else { return }
        let keyCode = event.keyCode
        let cgFlags = Self.cgFlags(from: event.modifierFlags)
        let isRecording = isRecordingProvider?() ?? false

        if event.type == .keyDown && keyCode == UInt16(kVK_Escape) && isRecording {
            isHotkeyHeld = false
            DispatchQueue.main.async { [weak self] in
                self?.onCancel?()
            }
            return
        }

        switch spec.kind {
        case .modifierOnly:
            if event.type == .flagsChanged {
                handleModifierEvent(keyCode: keyCode, flags: cgFlags)
            } else if event.type == .keyDown && isHotkeyHeld && keyCode != spec.keyCode {
                let elapsed = CFAbsoluteTimeGetCurrent() - modifierPressedAt
                if elapsed < 0.75 {
                    isHotkeyHeld = false
                    DispatchQueue.main.async { [weak self] in
                        self?.onCancel?()
                    }
                }
            }
        case .keyCombo:
            let relevant = HotkeySpec.relevantModifiers(from: event.modifierFlags)
            if event.type == .keyDown && !event.isARepeat && keyCode == spec.keyCode && relevant == spec.cgModifiers {
                isHotkeyHeld = true
                DispatchQueue.main.async { [weak self] in
                    self?.onTriggerDown?()
                }
            } else if event.type == .keyUp && isHotkeyHeld && keyCode == spec.keyCode {
                isHotkeyHeld = false
                if triggerMode == .hold {
                    DispatchQueue.main.async { [weak self] in
                        self?.onTriggerUp?()
                    }
                }
            }
        }
    }

    private func handleModifierEvent(keyCode: UInt16, flags: CGEventFlags) {
        guard keyCode == spec.keyCode,
              let expectedFlag = HotkeySpec.modifierFlag(forKeyCode: spec.keyCode) else {
            return
        }

        let isPressedNow = flags.contains(expectedFlag)
        let otherModifiers = HotkeySpec.relevantModifiers(from: flags).subtracting(expectedFlag)

        if isPressedNow && !isHotkeyHeld {
            // Do not start if another modifier is already held (e.g. Cmd+Option)
            guard otherModifiers.isEmpty else { return }
            isHotkeyHeld = true
            modifierPressedAt = CFAbsoluteTimeGetCurrent()
            DispatchQueue.main.async { [weak self] in
                self?.onTriggerDown?()
            }
        } else if !isPressedNow && isHotkeyHeld {
            isHotkeyHeld = false
            if triggerMode == .hold {
                DispatchQueue.main.async { [weak self] in
                    self?.onTriggerUp?()
                }
            }
        }
    }

    private static func cgFlags(from nsFlags: NSEvent.ModifierFlags) -> CGEventFlags {
        var flags: CGEventFlags = []
        if nsFlags.contains(.command) { flags.insert(.maskCommand) }
        if nsFlags.contains(.option) { flags.insert(.maskAlternate) }
        if nsFlags.contains(.control) { flags.insert(.maskControl) }
        if nsFlags.contains(.shift) { flags.insert(.maskShift) }
        if nsFlags.contains(.function) { flags.insert(.maskSecondaryFn) }
        return flags
    }
}
