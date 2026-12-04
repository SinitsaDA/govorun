import AppKit
import SwiftUI

enum HUDState: Equatable {
    case hidden
    case recording(level: Float, durationSec: Double, hotkeyHint: String)
    case transcribing
    case pasted(preview: String)
    case copied(preview: String)
    case cancelled
    case error(message: String)
}

@MainActor
final class HUDViewModel: ObservableObject {
    @Published var state: HUDState = .hidden
    @Published var bars: [CGFloat] = Array(repeating: 0.15, count: 14)

    func updateLevel(_ level: Float, durationSec: Double, hotkeyHint: String) {
        state = .recording(level: level, durationSec: durationSec, hotkeyHint: hotkeyHint)
        var next = bars
        next.removeFirst()
        let clamped = CGFloat(min(1.0, max(0.12, level)))
        next.append(clamped)
        bars = next
    }

    func resetBars() {
        bars = Array(repeating: 0.15, count: 14)
    }
}

private struct RecordingHUDContentView: View {
    @ObservedObject var viewModel: HUDViewModel

    var body: some View {
        Group {
            switch viewModel.state {
            case .hidden:
                EmptyView()

            case .recording(_, let duration, _):
                HStack(spacing: 12) {
                    Circle()
                        .fill(Color.red)
                        .frame(width: 9, height: 9)
                        .shadow(color: .red.opacity(0.8), radius: 4)

                    HStack(alignment: .center, spacing: 2.5) {
                        ForEach(0..<viewModel.bars.count, id: \.self) { idx in
                            Capsule()
                                .fill(Color.white.opacity(0.92))
                                .frame(width: 3, height: max(4, viewModel.bars[idx] * 20))
                                .animation(.easeOut(duration: 0.08), value: viewModel.bars[idx])
                        }
                    }
                    .frame(height: 22)

                    Text(formatDuration(duration))
                        .font(.system(size: 12, weight: .medium, design: .monospaced))
                        .foregroundStyle(.white.opacity(0.82))

                    Text("Esc")
                        .font(.system(size: 10, weight: .medium))
                        .foregroundStyle(.white.opacity(0.45))
                        .padding(.horizontal, 5)
                        .padding(.vertical, 2)
                        .background(Color.white.opacity(0.1), in: RoundedRectangle(cornerRadius: 4))
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 10)
                .background(pillBackground)

            case .transcribing:
                HStack(spacing: 10) {
                    ProgressView()
                        .controlSize(.small)
                        .colorScheme(.dark)
                    Text("Распознаю…")
                        .font(.system(size: 13, weight: .medium))
                        .foregroundStyle(.white)
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 10)
                .background(pillBackground)

            case .pasted(let preview):
                HStack(spacing: 8) {
                    Image(systemName: "checkmark.circle.fill")
                        .foregroundStyle(Color.green)
                    Text(preview.isEmpty ? "Вставлено" : preview)
                        .font(.system(size: 12, weight: .medium))
                        .foregroundStyle(.white)
                        .lineLimit(1)
                        .truncationMode(.tail)
                        .frame(maxWidth: 240, alignment: .leading)
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 9)
                .background(pillBackground)

            case .copied(let preview):
                HStack(spacing: 8) {
                    Image(systemName: "doc.on.clipboard.fill")
                        .foregroundStyle(Color.blue)
                    Text(preview.isEmpty ? "Скопировано" : "Скопировано: \(preview)")
                        .font(.system(size: 12, weight: .medium))
                        .foregroundStyle(.white)
                        .lineLimit(1)
                        .truncationMode(.tail)
                        .frame(maxWidth: 260, alignment: .leading)
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 9)
                .background(pillBackground)

            case .cancelled:
                HStack(spacing: 8) {
                    Image(systemName: "xmark.circle.fill")
                        .foregroundStyle(.secondary)
                    Text("Отменено")
                        .font(.system(size: 12, weight: .medium))
                        .foregroundStyle(.white.opacity(0.85))
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 9)
                .background(pillBackground)

            case .error(let message):
                HStack(spacing: 8) {
                    Image(systemName: "exclamationmark.triangle.fill")
                        .foregroundStyle(.orange)
                    Text(message)
                        .font(.system(size: 12, weight: .medium))
                        .foregroundStyle(.white)
                        .lineLimit(2)
                        .frame(maxWidth: 280, alignment: .leading)
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 9)
                .background(pillBackground)
            }
        }
        .fixedSize()
        .padding(8)
    }

    private var pillBackground: some View {
        Capsule()
            .fill(Color(nsColor: NSColor(calibratedWhite: 0.10, alpha: 0.90)))
            .overlay(
                Capsule()
                    .strokeBorder(Color.white.opacity(0.14), lineWidth: 1)
            )
            .shadow(color: .black.opacity(0.35), radius: 14, y: 6)
    }

    private func formatDuration(_ sec: Double) -> String {
        let total = max(0, Int(sec))
        return String(format: "%d:%02d", total / 60, total % 60)
    }
}

@MainActor
final class RecordingHUDPanel {
    private let viewModel = HUDViewModel()
    private var panel: NSPanel?
    private var hostingView: NSHostingView<RecordingHUDContentView>?
    private var hideWorkItem: DispatchWorkItem?

    private func ensurePanel() {
        if panel != nil { return }

        let content = RecordingHUDContentView(viewModel: viewModel)
        let hosting = NSHostingView(rootView: content)
        let p = NSPanel(
            contentRect: NSRect(x: 0, y: 0, width: 260, height: 56),
            styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered,
            defer: false
        )
        p.isOpaque = false
        p.backgroundColor = .clear
        p.hasShadow = false
        p.level = .statusBar
        p.ignoresMouseEvents = true
        p.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
        p.contentView = hosting

        self.hostingView = hosting
        self.panel = p
    }

    func showRecording(level: Float, durationSec: Double, hotkeyHint: String) {
        hideWorkItem?.cancel()
        ensurePanel()
        viewModel.updateLevel(level, durationSec: durationSec, hotkeyHint: hotkeyHint)
        repositionAndOrderFront()
    }

    func showTranscribing() {
        hideWorkItem?.cancel()
        ensurePanel()
        viewModel.state = .transcribing
        repositionAndOrderFront()
    }

    func showResult(pasted: Bool, preview: String) {
        hideWorkItem?.cancel()
        ensurePanel()
        viewModel.state = pasted ? .pasted(preview: preview) : .copied(preview: preview)
        repositionAndOrderFront()
        scheduleHide(after: 1.35)
    }

    func showCancelled() {
        hideWorkItem?.cancel()
        ensurePanel()
        viewModel.state = .cancelled
        repositionAndOrderFront()
        scheduleHide(after: 0.85)
    }

    func showError(_ message: String) {
        hideWorkItem?.cancel()
        ensurePanel()
        viewModel.state = .error(message: message)
        repositionAndOrderFront()
        scheduleHide(after: 2.5)
    }

    func hideImmediately() {
        hideWorkItem?.cancel()
        viewModel.state = .hidden
        viewModel.resetBars()
        panel?.orderOut(nil)
    }

    private func scheduleHide(after seconds: TimeInterval) {
        let item = DispatchWorkItem { [weak self] in
            self?.hideImmediately()
        }
        hideWorkItem = item
        DispatchQueue.main.asyncAfter(deadline: .now() + seconds, execute: item)
    }

    private func repositionAndOrderFront() {
        guard let panel, let hostingView else { return }
        hostingView.layoutSubtreeIfNeeded()
        let size = hostingView.fittingSize
        let screen = NSScreen.main ?? NSScreen.screens.first
        if let screen {
            let visible = screen.visibleFrame
            let x = visible.midX - size.width / 2
            let y = visible.maxY - size.height - 10
            panel.setFrame(NSRect(x: x, y: y, width: max(size.width, 120), height: max(size.height, 44)), display: true)
        }
        panel.orderFrontRegardless()
    }
}
