import AppKit
import SwiftUI

enum FloatingButtonMode: Equatable {
    case idle
    case recording(level: Float)
    case transcribing
    case busy
}

@MainActor
final class FloatingButtonViewModel: ObservableObject {
    @Published var mode: FloatingButtonMode = .busy
    @Published var isHovered: Bool = false
    @Published var isPressed: Bool = false
}

/// Pure SwiftUI circular glass button (uses @ObservedObject only — no @State macro for CLT compatibility).
private struct FloatingButtonContentView: View {
    @ObservedObject var viewModel: FloatingButtonViewModel

    var body: some View {
        TimelineView(.animation(minimumInterval: 1.0 / 30.0, paused: !isAnimated)) { timeline in
            let t = timeline.date.timeIntervalSinceReferenceDate
            ZStack {
                if case .recording(let level) = viewModel.mode {
                    let amp = Double(min(1.0, max(0.05, level)))
                    let pulse = 0.5 + 0.5 * abs(sin(t * 6.0))
                    Circle()
                        .fill(Color(red: 0.96, green: 0.25, blue: 0.37).opacity(0.28 + 0.28 * amp * pulse))
                        .frame(width: 50 + CGFloat(amp * 8.0 * pulse), height: 50 + CGFloat(amp * 8.0 * pulse))
                        .blur(radius: 3)
                }

                Circle()
                    .fill(backgroundGradient)
                    .frame(width: viewModel.isPressed ? 44 : 46, height: viewModel.isPressed ? 44 : 46)
                    .shadow(color: Color.black.opacity(0.32), radius: 5, x: 0, y: 2)
                    .overlay(
                        Circle()
                            .strokeBorder(borderColor, lineWidth: 1.2)
                    )

                iconView(t: t)
            }
            .frame(width: 60, height: 60)
        }
    }

    private var isAnimated: Bool {
        switch viewModel.mode {
        case .recording, .transcribing:
            return true
        case .idle, .busy:
            return false
        }
    }

    private var backgroundGradient: LinearGradient {
        switch viewModel.mode {
        case .recording:
            return LinearGradient(
                colors: [
                    Color(red: 0.95, green: 0.26, blue: 0.36),
                    Color(red: 0.78, green: 0.14, blue: 0.26)
                ],
                startPoint: .top,
                endPoint: .bottom
            )
        case .transcribing:
            return LinearGradient(
                colors: [
                    Color(red: 0.14, green: 0.65, blue: 0.95),
                    Color(red: 0.10, green: 0.44, blue: 0.85)
                ],
                startPoint: .top,
                endPoint: .bottom
            )
        case .busy:
            return LinearGradient(
                colors: [
                    Color(red: 0.22, green: 0.24, blue: 0.30),
                    Color(red: 0.16, green: 0.18, blue: 0.23)
                ],
                startPoint: .top,
                endPoint: .bottom
            )
        case .idle:
            if viewModel.isHovered {
                return LinearGradient(
                    colors: [
                        Color(red: 0.20, green: 0.48, blue: 0.96),
                        Color(red: 0.13, green: 0.34, blue: 0.80)
                    ],
                    startPoint: .top,
                    endPoint: .bottom
                )
            }
            return LinearGradient(
                colors: [
                    Color(red: 0.16, green: 0.24, blue: 0.42).opacity(0.95),
                    Color(red: 0.10, green: 0.14, blue: 0.26).opacity(0.95)
                ],
                startPoint: .top,
                endPoint: .bottom
            )
        }
    }

    private var borderColor: Color {
        switch viewModel.mode {
        case .recording:
            return Color.white.opacity(0.45)
        case .transcribing:
            return Color.cyan.opacity(0.65)
        case .busy:
            return Color.white.opacity(0.18)
        case .idle:
            return viewModel.isHovered ? Color.white.opacity(0.55) : Color.white.opacity(0.28)
        }
    }

    @ViewBuilder
    private func iconView(t: TimeInterval) -> some View {
        switch viewModel.mode {
        case .recording:
            RoundedRectangle(cornerRadius: 3.5, style: .continuous)
                .fill(Color.white)
                .frame(width: 14, height: 14)
        case .transcribing:
            HStack(spacing: 4) {
                ForEach(0..<3, id: \.self) { i in
                    Circle()
                        .fill(Color.white)
                        .frame(width: 5, height: 5)
                        .offset(y: CGFloat(sin(t * 6.5 - Double(i) * 0.75) * 3.0))
                }
            }
        case .busy:
            Image(systemName: "mic.fill")
                .font(.system(size: 18, weight: .semibold))
                .foregroundStyle(Color.white.opacity(0.45))
        case .idle:
            Image(systemName: "mic.fill")
                .font(.system(size: 19, weight: .semibold))
                .foregroundStyle(Color.white)
        }
    }
}

private final class NonActivatingFloatingPanel: NSPanel {
    override var canBecomeKey: Bool { false }
    override var canBecomeMain: Bool { false }
}

private final class FloatingButtonInteractionView: NSView {
    private let viewModel: FloatingButtonViewModel
    private let onToggle: () -> Void
    private let onMoved: (CGPoint) -> Void

    private var dragStartScreen: CGPoint = .zero
    private var dragStartOrigin: CGPoint = .zero
    private var didDrag: Bool = false
    private var trackingArea: NSTrackingArea?

    init(
        frame: NSRect,
        viewModel: FloatingButtonViewModel,
        onToggle: @escaping () -> Void,
        onMoved: @escaping (CGPoint) -> Void
    ) {
        self.viewModel = viewModel
        self.onToggle = onToggle
        self.onMoved = onMoved
        super.init(frame: frame)
    }

    required init?(coder: NSCoder) {
        fatalError("init(coder:) has not been implemented")
    }

    override func acceptsFirstMouse(for event: NSEvent?) -> Bool {
        true
    }

    override func hitTest(_ point: NSPoint) -> NSView? {
        bounds.contains(point) ? self : nil
    }

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        if let existing = trackingArea {
            removeTrackingArea(existing)
        }
        let area = NSTrackingArea(
            rect: bounds,
            options: [.mouseEnteredAndExited, .activeAlways, .inVisibleRect],
            owner: self,
            userInfo: nil
        )
        addTrackingArea(area)
        trackingArea = area
    }

    override func mouseEntered(with event: NSEvent) {
        Task { @MainActor in
            viewModel.isHovered = true
        }
        NSCursor.pointingHand.push()
    }

    override func mouseExited(with event: NSEvent) {
        Task { @MainActor in
            viewModel.isHovered = false
        }
        NSCursor.pop()
    }

    override func mouseDown(with event: NSEvent) {
        guard let win = window else { return }
        dragStartScreen = NSEvent.mouseLocation
        dragStartOrigin = win.frame.origin
        didDrag = false
        Task { @MainActor in
            viewModel.isPressed = true
        }
    }

    override func mouseDragged(with event: NSEvent) {
        guard let win = window else { return }
        let cur = NSEvent.mouseLocation
        let dx = cur.x - dragStartScreen.x
        let dy = cur.y - dragStartScreen.y
        if hypot(dx, dy) > 4.0 {
            didDrag = true
        }
        if didDrag {
            let proposed = CGPoint(x: dragStartOrigin.x + dx, y: dragStartOrigin.y + dy)
            let clamped = Self.clampOrigin(proposed, size: win.frame.size)
            win.setFrameOrigin(clamped)
        }
    }

    override func mouseUp(with event: NSEvent) {
        let wasDrag = didDrag
        didDrag = false
        let finalOrigin = window?.frame.origin
        Task { @MainActor in
            viewModel.isPressed = false
            if wasDrag {
                if let pt = finalOrigin {
                    onMoved(pt)
                }
            } else {
                onToggle()
            }
        }
    }

    static func clampOrigin(_ origin: CGPoint, size: CGSize) -> CGPoint {
        let screens = NSScreen.screens
        let containing = screens.first { $0.visibleFrame.insetBy(dx: -size.width, dy: -size.height).contains(origin) }
        guard let screen = containing ?? NSScreen.main ?? screens.first else { return origin }
        let vf = screen.visibleFrame
        let minX = vf.minX + 4
        let maxX = max(minX, vf.maxX - size.width - 4)
        let minY = vf.minY + 4
        let maxY = max(minY, vf.maxY - size.height - 4)
        return CGPoint(
            x: min(max(origin.x, minX), maxX),
            y: min(max(origin.y, minY), maxY)
        )
    }
}

@MainActor
final class FloatingButtonPanel {
    private let viewModel = FloatingButtonViewModel()
    private var panel: NonActivatingFloatingPanel?
    private let panelSize = CGSize(width: 60, height: 60)

    var onToggleRecording: (() -> Void)?
    var onPositionChanged: ((Double, Double) -> Void)?

    private var isEnabled: Bool = false

    func configure(enabled: Bool, x: Double?, y: Double?) {
        isEnabled = enabled
        if !enabled {
            panel?.orderOut(nil)
            return
        }
        ensurePanel()
        positionPanel(x: x, y: y)
        panel?.orderFrontRegardless()
    }

    func resetPosition() {
        guard isEnabled else { return }
        ensurePanel()
        positionPanel(x: nil, y: nil)
        panel?.orderFrontRegardless()
    }

    func setMode(_ mode: FloatingButtonMode) {
        viewModel.mode = mode
    }

    private func ensurePanel() {
        if panel != nil { return }

        let p = NonActivatingFloatingPanel(
            contentRect: NSRect(origin: .zero, size: panelSize),
            styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered,
            defer: false
        )
        p.isOpaque = false
        p.backgroundColor = .clear
        p.hasShadow = false
        p.hidesOnDeactivate = false
        p.level = .floating
        p.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]

        let container = FloatingButtonInteractionView(
            frame: NSRect(origin: .zero, size: panelSize),
            viewModel: viewModel,
            onToggle: { [weak self] in
                self?.onToggleRecording?()
            },
            onMoved: { [weak self] pt in
                self?.onPositionChanged?(Double(pt.x), Double(pt.y))
            }
        )
        container.autoresizingMask = [.width, .height]

        let hosting = NSHostingView(rootView: FloatingButtonContentView(viewModel: viewModel))
        hosting.frame = container.bounds
        hosting.autoresizingMask = [.width, .height]
        container.addSubview(hosting)

        p.contentView = container
        self.panel = p
    }

    private func positionPanel(x: Double?, y: Double?) {
        guard let panel else { return }
        let origin: CGPoint
        if let x, let y {
            origin = FloatingButtonInteractionView.clampOrigin(CGPoint(x: x, y: y), size: panelSize)
        } else if let screen = NSScreen.main ?? NSScreen.screens.first {
            let vf = screen.visibleFrame
            origin = CGPoint(
                x: vf.maxX - panelSize.width - 24,
                y: vf.minY + 32
            )
        } else {
            origin = CGPoint(x: 100, y: 100)
        }
        panel.setFrame(NSRect(origin: origin, size: panelSize), display: true)
    }
}
