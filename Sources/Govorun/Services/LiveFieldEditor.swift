import AppKit
import ApplicationServices
import Carbon.HIToolbox
import Foundation

/// Direct real-time live field editor for macOS (hybrid 2-tier engine):
/// - Tier 1 (Native AppKit / Cocoa fields — Notes, TextEdit, Mail, Messages, Settings test box):
///   instant UTF-16 range diff via macOS Accessibility API (`AXUIElement`), verifying cursor & range.
/// - Tier 2 (Universal fallback — Chrome, Safari, Arc, Telegram, WhatsApp, Antigravity, VS Code,
///   Slack, Notion, Word, Terminal, Electron/web inputs):
///   real-time minimal diff via isolated `CGEvent` Unicode keystrokes + `kVK_Delete` Backspace
///   (`CGEventSource(.privateState)` + `flags = []` on `.cgSessionEventTap` so held push-to-talk
///   modifier keys never corrupt typed characters or Backspace).
/// - Always skips password fields (`AXSecureTextField`) and halts immediately if the user switches apps.
final class LiveFieldEditor: @unchecked Sendable {
    private enum Backend {
        case accessibility(AXUIElement, pid: pid_t)
        case cgEvent(pid: pid_t)
    }

    private static let editableRoles: Set<String> = [
        kAXTextAreaRole as String,
        kAXTextFieldRole as String,
        kAXComboBoxRole as String
    ]

    private static let nonEditableRoles: Set<String> = [
        kAXButtonRole as String,
        kAXCheckBoxRole as String,
        kAXRadioButtonRole as String,
        kAXMenuItemRole as String,
        kAXMenuRole as String,
        kAXMenuBarItemRole as String,
        kAXPopUpButtonRole as String,
        kAXSliderRole as String,
        kAXToolbarRole as String,
        kAXTabGroupRole as String
    ]

    private var backend: Backend
    private var startOffset: Int?
    private var currentRegion: String = ""
    private(set) var isHalted: Bool = false

    var hasTyped: Bool {
        !currentRegion.isEmpty
    }

    private init(backend: Backend) {
        self.backend = backend
    }

    static func attachToFocusedField() -> LiveFieldEditor? {
        let frontApp = NSWorkspace.shared.frontmostApplication
        let frontPID = frontApp?.processIdentifier ?? 0
        let frontBundle = frontApp?.bundleIdentifier ?? ""

        let focusedEl = focusedAccessibilityElement()
        var focusedRole: String? = nil

        if let el = focusedEl {
            AXUIElementSetMessagingTimeout(el, 0.25)

            // Never live-type into password fields
            if stringAttribute(el, kAXSubroleAttribute) == "AXSecureTextField" {
                return nil
            }

            focusedRole = stringAttribute(el, kAXRoleAttribute)

            // Tier 1: verified native Accessibility range editing
            var elPid: pid_t = frontPID
            _ = AXUIElementGetPid(el, &elPid)

            if let role = focusedRole,
               editableRoles.contains(role),
               isAttributeSettable(el, kAXSelectedTextAttribute),
               isAttributeSettable(el, kAXSelectedTextRangeAttribute),
               supportsStringForRange(el),
               !isInsideWebArea(el) {
                let editor = LiveFieldEditor(backend: .accessibility(el, pid: elPid))
                if editor.currentSelection(of: el) != nil {
                    return editor
                }
            }
        }

        // Tier 2: universal CGEvent Unicode live typing (browsers, Electron, Telegram, IDE, Terminal, etc.)
        guard frontPID > 0 else { return nil }
        if frontBundle == "com.apple.dock" || frontBundle == "com.apple.loginwindow" {
            return nil
        }
        if frontBundle == "com.apple.finder" {
            // In Finder, only live-type when renaming a file or typing in search bar — never onto desktop icons
            guard let role = focusedRole, editableRoles.contains(role) else {
                return nil
            }
        }
        if let role = focusedRole, nonEditableRoles.contains(role) {
            return nil
        }

        return LiveFieldEditor(backend: .cgEvent(pid: frontPID))
    }

    @discardableResult
    func apply(_ target: String) -> Bool {
        guard !isHalted else { return false }
        if target == currentRegion { return true }

        switch backend {
        case .accessibility(let el, let pid):
            if applyAccessibility(el, target: target) {
                return true
            }
            // If native AX rejected our very first write (nothing typed yet), seamlessly switch to CGEvent
            if currentRegion.isEmpty && pid > 0 {
                backend = .cgEvent(pid: pid)
                startOffset = nil
                return applyCGEvent(pid: pid, target: target)
            }
            isHalted = true
            return false

        case .cgEvent(let pid):
            return applyCGEvent(pid: pid, target: target)
        }
    }

    func clearTypedDraft() {
        guard !currentRegion.isEmpty, !isHalted else { return }
        _ = apply("")
    }

    // MARK: - Tier 1: Native Accessibility (AXUIElement)

    private func applyAccessibility(_ element: AXUIElement, target: String) -> Bool {
        guard let sel = currentSelection(of: element) else {
            return false
        }

        let before = currentRegion
        let beforeSpan = before.utf16.count
        let start: Int
        if let known = startOffset {
            start = known
            guard sel.location == start + beforeSpan, sel.length == 0 else {
                return false
            }
            if beforeSpan > 0, textForRange(of: element, CFRange(location: start, length: beforeSpan)) != before {
                return false
            }
        } else {
            start = sel.location
            startOffset = start
        }

        let diff = Self.minimalUTF16Diff(from: before, to: target)
        let atCaret = (diff.location == beforeSpan && diff.length == 0)
        if !atCaret {
            guard selectRange(of: element, CFRange(location: start + diff.location, length: diff.length)) else {
                return false
            }
        }
        guard setSelectedText(of: element, diff.replacement) else {
            return false
        }

        let newSpan = target.utf16.count
        let endLoc = start + newSpan
        if diff.location + diff.length != beforeSpan {
            guard selectRange(of: element, CFRange(location: endLoc, length: 0)) else {
                return false
            }
        }

        if newSpan > 0, textForRange(of: element, CFRange(location: start, length: newSpan)) != target {
            currentRegion = target
            return false
        }
        guard let afterSel = currentSelection(of: element), afterSel.location == endLoc, afterSel.length == 0 else {
            currentRegion = target
            return false
        }

        currentRegion = target
        return true
    }

    // MARK: - Tier 2: Universal CGEvent Unicode Typing

    private func applyCGEvent(pid: pid_t, target: String) -> Bool {
        // Safety guard: never type if user switched to another application mid-dictation
        guard let frontPID = NSWorkspace.shared.frontmostApplication?.processIdentifier,
              frontPID == pid else {
            isHalted = true
            return false
        }

        // Safety guard: stop immediately if focus moved into a password field
        if Self.isFocusedElementSecure() {
            isHalted = true
            return false
        }

        let oldChars = Array(currentRegion)
        let newChars = Array(target)
        var common = 0
        let limit = min(oldChars.count, newChars.count)
        while common < limit && oldChars[common] == newChars[common] {
            common += 1
        }

        let backspaces = oldChars.count - common
        let suffix: [Character] = common < newChars.count ? Array(newChars[common...]) : []

        if backspaces == 0 && suffix.isEmpty {
            currentRegion = target
            return true
        }

        // Private event source is isolated from physically held modifier keys (e.g. Right Option / Control in Hold mode)
        let source = CGEventSource(stateID: .privateState)

        if backspaces > 0 {
            let delKey = CGKeyCode(kVK_Delete)
            for _ in 0..<backspaces {
                guard let down = CGEvent(keyboardEventSource: source, virtualKey: delKey, keyDown: true),
                      let up = CGEvent(keyboardEventSource: source, virtualKey: delKey, keyDown: false) else {
                    isHalted = true
                    return false
                }
                down.flags = []
                up.flags = []
                down.post(tap: .cgSessionEventTap)
                up.post(tap: .cgSessionEventTap)
                usleep(700)
            }
        }

        if !suffix.isEmpty {
            let returnKey = CGKeyCode(kVK_Return)
            for ch in suffix {
                if ch == "\n" {
                    // Shift+Return inserts a newline safely in chat/web apps without prematurely submitting the message
                    if let down = CGEvent(keyboardEventSource: source, virtualKey: returnKey, keyDown: true),
                       let up = CGEvent(keyboardEventSource: source, virtualKey: returnKey, keyDown: false) {
                        down.flags = .maskShift
                        up.flags = .maskShift
                        down.post(tap: .cgSessionEventTap)
                        up.post(tap: .cgSessionEventTap)
                        usleep(700)
                    }
                    continue
                }

                var utf16 = Array(String(ch).utf16)
                guard !utf16.isEmpty,
                      let down = CGEvent(keyboardEventSource: source, virtualKey: 0, keyDown: true),
                      let up = CGEvent(keyboardEventSource: source, virtualKey: 0, keyDown: false) else {
                    isHalted = true
                    return false
                }
                down.flags = []
                up.flags = []
                down.keyboardSetUnicodeString(stringLength: utf16.count, unicodeString: &utf16)
                down.post(tap: .cgSessionEventTap)
                up.post(tap: .cgSessionEventTap)
                usleep(600)
            }
        }

        currentRegion = target
        return true
    }

    // MARK: - Helpers

    private static func focusedAccessibilityElement() -> AXUIElement? {
        let systemWide = AXUIElementCreateSystemWide()
        var focusedRef: CFTypeRef?
        let status = AXUIElementCopyAttributeValue(
            systemWide,
            kAXFocusedUIElementAttribute as CFString,
            &focusedRef
        )
        guard status == .success, let ref = focusedRef, CFGetTypeID(ref) == AXUIElementGetTypeID() else {
            return nil
        }
        return unsafeDowncast(ref, to: AXUIElement.self)
    }

    private static func isFocusedElementSecure() -> Bool {
        guard let el = focusedAccessibilityElement() else { return false }
        AXUIElementSetMessagingTimeout(el, 0.15)
        return stringAttribute(el, kAXSubroleAttribute) == "AXSecureTextField"
    }

    private static func minimalUTF16Diff(from old: String, to new: String) -> (location: Int, length: Int, replacement: String) {
        var oldStart = old.startIndex
        var newStart = new.startIndex
        while oldStart < old.endIndex && newStart < new.endIndex && old[oldStart] == new[newStart] {
            old.formIndex(after: &oldStart)
            new.formIndex(after: &newStart)
        }
        var oldEnd = old.endIndex
        var newEnd = new.endIndex
        while oldEnd > oldStart && newEnd > newStart {
            let prevOld = old.index(before: oldEnd)
            let prevNew = new.index(before: newEnd)
            guard old[prevOld] == new[prevNew] else { break }
            oldEnd = prevOld
            newEnd = prevNew
        }
        let loc = old[..<oldStart].utf16.count
        let len = old[oldStart..<oldEnd].utf16.count
        return (loc, len, String(new[newStart..<newEnd]))
    }

    private static func stringAttribute(_ el: AXUIElement, _ attr: String) -> String? {
        var ref: CFTypeRef?
        guard AXUIElementCopyAttributeValue(el, attr as CFString, &ref) == .success else { return nil }
        return ref as? String
    }

    private static func parentElement(_ el: AXUIElement) -> AXUIElement? {
        var ref: CFTypeRef?
        guard AXUIElementCopyAttributeValue(el, kAXParentAttribute as CFString, &ref) == .success,
              let ref, CFGetTypeID(ref) == AXUIElementGetTypeID() else {
            return nil
        }
        return unsafeDowncast(ref, to: AXUIElement.self)
    }

    private static func isAttributeSettable(_ el: AXUIElement, _ attr: String) -> Bool {
        var settable: DarwinBoolean = false
        return AXUIElementIsAttributeSettable(el, attr as CFString, &settable) == .success && settable.boolValue
    }

    private static func supportsStringForRange(_ el: AXUIElement) -> Bool {
        var names: CFArray?
        guard AXUIElementCopyParameterizedAttributeNames(el, &names) == .success,
              let list = names as? [String] else {
            return false
        }
        return list.contains(kAXStringForRangeParameterizedAttribute as String)
    }

    private static func isInsideWebArea(_ el: AXUIElement) -> Bool {
        var current: AXUIElement? = el
        for _ in 0..<40 {
            guard let node = current else { return false }
            if stringAttribute(node, kAXRoleAttribute) == "AXWebArea" {
                return true
            }
            current = parentElement(node)
        }
        return false
    }

    private func currentSelection(of element: AXUIElement) -> CFRange? {
        var ref: CFTypeRef?
        guard AXUIElementCopyAttributeValue(element, kAXSelectedTextRangeAttribute as CFString, &ref) == .success,
              let ref, CFGetTypeID(ref) == AXValueGetTypeID() else {
            return nil
        }
        var range = CFRange()
        guard AXValueGetValue(unsafeDowncast(ref, to: AXValue.self), .cfRange, &range) else {
            return nil
        }
        return range
    }

    private func textForRange(of element: AXUIElement, _ range: CFRange) -> String? {
        guard range.length > 0 else { return "" }
        var q = range
        guard let param = AXValueCreate(.cfRange, &q) else { return nil }
        var ref: CFTypeRef?
        guard AXUIElementCopyParameterizedAttributeValue(
            element,
            kAXStringForRangeParameterizedAttribute as CFString,
            param,
            &ref
        ) == .success else {
            return nil
        }
        return ref as? String
    }

    private func selectRange(of element: AXUIElement, _ range: CFRange) -> Bool {
        var r = range
        guard let val = AXValueCreate(.cfRange, &r) else { return false }
        return AXUIElementSetAttributeValue(element, kAXSelectedTextRangeAttribute as CFString, val) == .success
    }

    private func setSelectedText(of element: AXUIElement, _ text: String) -> Bool {
        AXUIElementSetAttributeValue(element, kAXSelectedTextAttribute as CFString, text as CFString) == .success
    }
}
