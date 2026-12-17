import AppKit
import ApplicationServices
import Foundation

/// Direct real-time live field editor via macOS Accessibility API (`AXUIElement`).
/// Inspired by Telegram Dictator's `DictationFieldEditor` (MIT License):
/// - Appends/replaces only the minimal UTF-16 diff directly inside the active native field.
/// - Verifies cursor position and previous text before & after every change so user edits are never clobbered.
/// - Automatically skips password fields and `AXWebArea` (browsers/Electron) where range editing is unreliable,
///   allowing seamless fallback to HUD preview + Cmd+V paste.
final class LiveFieldEditor: @unchecked Sendable {
    private static let editableRoles: Set<String> = [
        kAXTextAreaRole as String,
        kAXTextFieldRole as String,
        kAXComboBoxRole as String
    ]

    private let element: AXUIElement
    private var startOffset: Int?
    private var currentRegion: String = ""
    private(set) var isHalted: Bool = false

    var hasTyped: Bool {
        !currentRegion.isEmpty
    }

    private init(element: AXUIElement) {
        self.element = element
    }

    static func attachToFocusedField() -> LiveFieldEditor? {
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
        let el = unsafeDowncast(ref, to: AXUIElement.self)

        var pid: pid_t = 0
        guard AXUIElementGetPid(el, &pid) == .success, pid != getpid() else {
            return nil
        }

        AXUIElementSetMessagingTimeout(el, 0.25)

        guard let role = stringAttribute(el, kAXRoleAttribute), editableRoles.contains(role) else {
            return nil
        }
        if stringAttribute(el, kAXSubroleAttribute) == "AXSecureTextField" {
            return nil
        }
        guard isAttributeSettable(el, kAXSelectedTextAttribute),
              isAttributeSettable(el, kAXSelectedTextRangeAttribute),
              supportsStringForRange(el),
              !isInsideWebArea(el) else {
            return nil
        }

        let editor = LiveFieldEditor(element: el)
        guard editor.currentSelection() != nil else {
            return nil
        }
        return editor
    }

    @discardableResult
    func apply(_ target: String) -> Bool {
        guard !isHalted else { return false }
        if target == currentRegion { return true }

        guard let sel = currentSelection() else {
            isHalted = true
            return false
        }

        let before = currentRegion
        let beforeSpan = before.utf16.count
        let start: Int
        if let known = startOffset {
            start = known
            guard sel.location == start + beforeSpan, sel.length == 0 else {
                isHalted = true
                return false
            }
            if beforeSpan > 0, textForRange(CFRange(location: start, length: beforeSpan)) != before {
                isHalted = true
                return false
            }
        } else {
            start = sel.location
            startOffset = start
        }

        let diff = Self.minimalUTF16Diff(from: before, to: target)
        let atCaret = (diff.location == beforeSpan && diff.length == 0)
        if !atCaret {
            guard selectRange(CFRange(location: start + diff.location, length: diff.length)) else {
                isHalted = true
                return false
            }
        }
        guard setSelectedText(diff.replacement) else {
            isHalted = true
            return false
        }

        let newSpan = target.utf16.count
        let endLoc = start + newSpan
        if diff.location + diff.length != beforeSpan {
            guard selectRange(CFRange(location: endLoc, length: 0)) else {
                isHalted = true
                return false
            }
        }

        if newSpan > 0, textForRange(CFRange(location: start, length: newSpan)) != target {
            currentRegion = target
            isHalted = true
            return false
        }
        guard let afterSel = currentSelection(), afterSel.location == endLoc, afterSel.length == 0 else {
            currentRegion = target
            isHalted = true
            return false
        }

        currentRegion = target
        return true
    }

    func clearTypedDraft() {
        guard !currentRegion.isEmpty, !isHalted else { return }
        _ = apply("")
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

    private func currentSelection() -> CFRange? {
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

    private func textForRange(_ range: CFRange) -> String? {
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

    private func selectRange(_ range: CFRange) -> Bool {
        var r = range
        guard let val = AXValueCreate(.cfRange, &r) else { return false }
        return AXUIElementSetAttributeValue(element, kAXSelectedTextRangeAttribute as CFString, val) == .success
    }

    private func setSelectedText(_ text: String) -> Bool {
        AXUIElementSetAttributeValue(element, kAXSelectedTextAttribute as CFString, text as CFString) == .success
    }
}
