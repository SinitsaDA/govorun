import AppKit
import Carbon.HIToolbox
import Foundation

struct TextInserter {
    static func applyReplacements(to text: String, rules: [ReplacementRule]) -> String {
        var result = text
        for rule in rules where rule.enabled {
            let pattern = rule.from.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !pattern.isEmpty else { continue }
            let escaped = NSRegularExpression.escapedPattern(for: pattern)
            let regexPattern = "(?<![\\p{L}\\p{N}])\(escaped)(?![\\p{L}\\p{N}])"
            let options: NSRegularExpression.Options = rule.caseInsensitive ? [.caseInsensitive] : []
            if let regex = try? NSRegularExpression(pattern: regexPattern, options: options) {
                let range = NSRange(result.startIndex..<result.endIndex, in: result)
                let template = NSRegularExpression.escapedTemplate(for: rule.to)
                result = regex.stringByReplacingMatches(in: result, options: [], range: range, withTemplate: template)
            }
        }
        return result
    }

    static func copyToClipboard(_ text: String) {
        let pb = NSPasteboard.general
        pb.clearContents()
        pb.setString(text, forType: .string)
    }

    /// Inserts text into the active app via Cmd+V, optionally restoring the prior clipboard contents.
    /// Returns true if paste event was scheduled, false if only copied (e.g. copyOnly or no Accessibility).
    @MainActor
    static func insert(_ text: String, copyOnly: Bool, restoreClipboard: Bool, hasAccessibility: Bool) -> Bool {
        let pb = NSPasteboard.general

        if copyOnly || !hasAccessibility {
            pb.clearContents()
            pb.setString(text, forType: .string)
            return false
        }

        let snapshot: [[NSPasteboard.PasteboardType: Data]] = restoreClipboard ? capturePasteboard(pb) : []

        pb.clearContents()
        pb.setString(text, forType: .string)
        if restoreClipboard {
            // Signal clipboard history managers not to archive this transient swap
            pb.setData(Data(), forType: NSPasteboard.PasteboardType("org.nspasteboard.TransientType"))
        }
        let ourChangeCount = pb.changeCount

        // Short settle delay so the pasteboard server & target app observe the new clipboard before Cmd+V
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.03) {
            postCommandV()
        }

        if restoreClipboard {
            // Generous 500ms delay so Electron/Chromium apps finish reading the clipboard before restoration
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.50) {
                guard pb.changeCount == ourChangeCount else { return }
                restorePasteboard(pb, from: snapshot)
            }
        }
        return true
    }

    private static func capturePasteboard(_ pb: NSPasteboard) -> [[NSPasteboard.PasteboardType: Data]] {
        guard let items = pb.pasteboardItems, !items.isEmpty else { return [] }
        return items.compactMap { item in
            var dict: [NSPasteboard.PasteboardType: Data] = [:]
            for type in item.types {
                if let data = item.data(forType: type) {
                    dict[type] = data
                }
            }
            return dict.isEmpty ? nil : dict
        }
    }

    private static func restorePasteboard(_ pb: NSPasteboard, from snapshot: [[NSPasteboard.PasteboardType: Data]]) {
        pb.clearContents()
        guard !snapshot.isEmpty else { return }
        let items: [NSPasteboardItem] = snapshot.map { dict in
            let item = NSPasteboardItem()
            for (type, data) in dict {
                item.setData(data, forType: type)
            }
            return item
        }
        pb.writeObjects(items)
    }

    private static func postCommandV() {
        guard let source = CGEventSource(stateID: .combinedSessionState) ?? CGEventSource(stateID: .hidSystemState) else {
            return
        }
        let vKey = CGKeyCode(kVK_ANSI_V)
        guard let keyDown = CGEvent(keyboardEventSource: source, virtualKey: vKey, keyDown: true),
              let keyUp = CGEvent(keyboardEventSource: source, virtualKey: vKey, keyDown: false) else {
            return
        }
        keyDown.flags = .maskCommand
        keyUp.flags = .maskCommand
        keyDown.post(tap: .cghidEventTap)

        DispatchQueue.main.asyncAfter(deadline: .now() + 0.015) {
            keyUp.post(tap: .cghidEventTap)
        }
    }
}
