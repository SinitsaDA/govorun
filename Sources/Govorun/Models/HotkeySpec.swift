import AppKit
import Carbon.HIToolbox
import Foundation

enum HotkeyKind: String, Codable, Equatable {
    case modifierOnly
    case keyCombo
}

struct HotkeySpec: Codable, Equatable, Hashable {
    var kind: HotkeyKind
    var keyCode: UInt16
    var modifiersRaw: UInt64

    var cgModifiers: CGEventFlags {
        CGEventFlags(rawValue: modifiersRaw)
    }

    static let rightOption = HotkeySpec(
        kind: .modifierOnly,
        keyCode: UInt16(kVK_RightOption),
        modifiersRaw: CGEventFlags.maskAlternate.rawValue
    )

    static let leftOption = HotkeySpec(
        kind: .modifierOnly,
        keyCode: UInt16(kVK_Option),
        modifiersRaw: CGEventFlags.maskAlternate.rawValue
    )

    static let fnKey = HotkeySpec(
        kind: .modifierOnly,
        keyCode: UInt16(kVK_Function),
        modifiersRaw: CGEventFlags.maskSecondaryFn.rawValue
    )

    static let rightCommand = HotkeySpec(
        kind: .modifierOnly,
        keyCode: UInt16(kVK_RightCommand),
        modifiersRaw: CGEventFlags.maskCommand.rawValue
    )

    static let optionSpace = HotkeySpec(
        kind: .keyCombo,
        keyCode: UInt16(kVK_Space),
        modifiersRaw: CGEventFlags.maskAlternate.rawValue
    )

    static let presets: [(title: String, spec: HotkeySpec)] = [
        ("Правый ⌥ (Option)", .rightOption),
        ("Fn (Глобус)", .fnKey),
        ("Левый ⌥ (Option)", .leftOption),
        ("Правый ⌘ (Command)", .rightCommand),
        ("⌥ + Пробел", .optionSpace)
    ]

    static func modifierFlag(forKeyCode keyCode: UInt16) -> CGEventFlags? {
        switch Int(keyCode) {
        case kVK_Function:
            return .maskSecondaryFn
        case kVK_Option, kVK_RightOption:
            return .maskAlternate
        case kVK_Command, kVK_RightCommand:
            return .maskCommand
        case kVK_Control, kVK_RightControl:
            return .maskControl
        case kVK_Shift, kVK_RightShift:
            return .maskShift
        default:
            return nil
        }
    }

    static func isModifierKeyCode(_ keyCode: UInt16) -> Bool {
        modifierFlag(forKeyCode: keyCode) != nil
    }

    static func relevantModifiers(from flags: CGEventFlags) -> CGEventFlags {
        let mask: CGEventFlags = [.maskCommand, .maskAlternate, .maskControl, .maskShift]
        return flags.intersection(mask)
    }

    static func relevantModifiers(from nsFlags: NSEvent.ModifierFlags) -> CGEventFlags {
        var result: CGEventFlags = []
        if nsFlags.contains(.command) { result.insert(.maskCommand) }
        if nsFlags.contains(.option) { result.insert(.maskAlternate) }
        if nsFlags.contains(.control) { result.insert(.maskControl) }
        if nsFlags.contains(.shift) { result.insert(.maskShift) }
        return result
    }

    var displayName: String {
        if kind == .modifierOnly {
            switch Int(keyCode) {
            case kVK_Function: return "Fn (Глобус)"
            case kVK_RightOption: return "Правый ⌥ (Option)"
            case kVK_Option: return "Левый ⌥ (Option)"
            case kVK_RightCommand: return "Правый ⌘ (Command)"
            case kVK_Command: return "Левый ⌘ (Command)"
            case kVK_RightControl: return "Правый ⌃ (Control)"
            case kVK_Control: return "Левый ⌃ (Control)"
            case kVK_RightShift: return "Правый ⇧ (Shift)"
            case kVK_Shift: return "Левый ⇧ (Shift)"
            default: return "Клавиша #\(keyCode)"
            }
        }

        var parts: [String] = []
        let flags = cgModifiers
        if flags.contains(.maskControl) { parts.append("⌃") }
        if flags.contains(.maskAlternate) { parts.append("⌥") }
        if flags.contains(.maskShift) { parts.append("⇧") }
        if flags.contains(.maskCommand) { parts.append("⌘") }
        parts.append(Self.keyName(for: keyCode))
        return parts.joined(separator: " + ")
    }

    var shortBadge: String {
        if kind == .modifierOnly {
            switch Int(keyCode) {
            case kVK_Function: return "Fn"
            case kVK_RightOption: return "Прав. ⌥"
            case kVK_Option: return "Лев. ⌥"
            case kVK_RightCommand: return "Прав. ⌘"
            case kVK_Command: return "Лев. ⌘"
            case kVK_RightControl: return "Прав. ⌃"
            case kVK_Control: return "Лев. ⌃"
            case kVK_RightShift: return "Прав. ⇧"
            case kVK_Shift: return "Лев. ⇧"
            default: return "#\(keyCode)"
            }
        }
        return displayName.replacingOccurrences(of: " + ", with: "")
    }

    static func keyName(for keyCode: UInt16) -> String {
        switch Int(keyCode) {
        case kVK_Space: return "Пробел"
        case kVK_Return: return "Return"
        case kVK_Tab: return "Tab"
        case kVK_Delete: return "Delete"
        case kVK_Escape: return "Esc"
        case kVK_ForwardDelete: return "Del"
        case kVK_Home: return "Home"
        case kVK_End: return "End"
        case kVK_PageUp: return "PageUp"
        case kVK_PageDown: return "PageDown"
        case kVK_LeftArrow: return "←"
        case kVK_RightArrow: return "→"
        case kVK_UpArrow: return "↑"
        case kVK_DownArrow: return "↓"
        case kVK_F1: return "F1"
        case kVK_F2: return "F2"
        case kVK_F3: return "F3"
        case kVK_F4: return "F4"
        case kVK_F5: return "F5"
        case kVK_F6: return "F6"
        case kVK_F7: return "F7"
        case kVK_F8: return "F8"
        case kVK_F9: return "F9"
        case kVK_F10: return "F10"
        case kVK_F11: return "F11"
        case kVK_F12: return "F12"
        case kVK_F13: return "F13"
        case kVK_F14: return "F14"
        case kVK_F15: return "F15"
        case kVK_F16: return "F16"
        case kVK_F17: return "F17"
        case kVK_F18: return "F18"
        case kVK_F19: return "F19"
        case kVK_F20: return "F20"
        case kVK_ANSI_A: return "A"
        case kVK_ANSI_B: return "B"
        case kVK_ANSI_C: return "C"
        case kVK_ANSI_D: return "D"
        case kVK_ANSI_E: return "E"
        case kVK_ANSI_F: return "F"
        case kVK_ANSI_G: return "G"
        case kVK_ANSI_H: return "H"
        case kVK_ANSI_I: return "I"
        case kVK_ANSI_J: return "J"
        case kVK_ANSI_K: return "K"
        case kVK_ANSI_L: return "L"
        case kVK_ANSI_M: return "M"
        case kVK_ANSI_N: return "N"
        case kVK_ANSI_O: return "O"
        case kVK_ANSI_P: return "P"
        case kVK_ANSI_Q: return "Q"
        case kVK_ANSI_R: return "R"
        case kVK_ANSI_S: return "S"
        case kVK_ANSI_T: return "T"
        case kVK_ANSI_U: return "U"
        case kVK_ANSI_V: return "V"
        case kVK_ANSI_W: return "W"
        case kVK_ANSI_X: return "X"
        case kVK_ANSI_Y: return "Y"
        case kVK_ANSI_Z: return "Z"
        case kVK_ANSI_0: return "0"
        case kVK_ANSI_1: return "1"
        case kVK_ANSI_2: return "2"
        case kVK_ANSI_3: return "3"
        case kVK_ANSI_4: return "4"
        case kVK_ANSI_5: return "5"
        case kVK_ANSI_6: return "6"
        case kVK_ANSI_7: return "7"
        case kVK_ANSI_8: return "8"
        case kVK_ANSI_9: return "9"
        case kVK_ANSI_Minus: return "-"
        case kVK_ANSI_Equal: return "="
        case kVK_ANSI_LeftBracket: return "["
        case kVK_ANSI_RightBracket: return "]"
        case kVK_ANSI_Backslash: return "\\"
        case kVK_ANSI_Semicolon: return ";"
        case kVK_ANSI_Quote: return "'"
        case kVK_ANSI_Comma: return ","
        case kVK_ANSI_Period: return "."
        case kVK_ANSI_Slash: return "/"
        case kVK_ANSI_Grave: return "`"
        default: return "Key(\(keyCode))"
        }
    }
}
