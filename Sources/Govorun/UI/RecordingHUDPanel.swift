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
    @Published var position: HUDPosition = .notch
    @Published var style: HUDAnimationStyle = .flow
    @Published var level: Double = 0.2
    @Published var bars: [Double] = Array(repeating: 0.16, count: 15)
    @Published var notchHeight: CGFloat = 0
    @Published var notchWidth: CGFloat = 0

    var hasPhysicalNotch: Bool {
        notchHeight > 0 && notchWidth > 60
    }

    func updateRecording(level: Float, durationSec: Double, hotkeyHint: String) {
        let clamped = Double(min(1.0, max(0.08, level)))
        self.level = clamped
        state = .recording(level: level, durationSec: durationSec, hotkeyHint: hotkeyHint)

        var next = bars
        let mid = next.count / 2
        for i in 0..<next.count {
            let dist = abs(i - mid)
            if dist == 0 {
                next[i] = next[i] * 0.35 + clamped * 0.65
            } else {
                let neighbor = i < mid ? bars[i + 1] : bars[i - 1]
                let envelope = max(0.22, 1.0 - Double(dist) * 0.11)
                next[i] = next[i] * 0.45 + neighbor * 0.55 * envelope
            }
        }
        bars = next
    }

    func resetBars() {
        level = 0.15
        bars = Array(repeating: 0.16, count: 15)
    }
}

/// Reusable animated visualizer used both in the floating HUD and in Settings live previews.
struct VoiceAnimationView: View {
    let style: HUDAnimationStyle
    let level: Double
    let bars: [Double]
    let isTranscribing: Bool
    let isDemo: Bool

    var body: some View {
        TimelineView(.animation(minimumInterval: 1.0 / 60.0)) { timeline in
            let t = timeline.date.timeIntervalSinceReferenceDate
            let effectiveLevel: Double = isDemo
                ? (0.35 + 0.45 * abs(sin(t * 2.7)) * (0.6 + 0.4 * sin(t * 6.3)))
                : (isTranscribing ? 0.38 : level)

            switch style {
            case .flow:
                flowCanvas(t: t, amp: effectiveLevel)
            case .aurora:
                auroraRibbon(t: t, amp: effectiveLevel)
            case .spectrum:
                spectrumCanvas(t: t, amp: effectiveLevel)
            case .pulse:
                pulseCanvas(t: t, amp: effectiveLevel)
            case .dots:
                dotsCanvas(t: t, amp: effectiveLevel)
            }
        }
    }

    private func flowCanvas(t: Double, amp: Double) -> some View {
        Canvas { ctx, size in
            let midY = size.height / 2
            let w = size.width
            let layers: [(speed: Double, freq: Double, phase: Double, scale: Double, colors: [Color], width: CGFloat)] = [
                (4.6, 2.0, 0.0, 1.00, [Color.cyan, Color.blue, Color.purple], 2.2),
                (3.4, 2.8, 1.7, 0.72, [Color.mint.opacity(0.85), Color.cyan.opacity(0.9), Color.indigo], 1.7),
                (5.8, 1.5, 3.1, 0.55, [Color.pink.opacity(0.7), Color.purple.opacity(0.85), Color.cyan.opacity(0.8)], 1.3)
            ]

            for layer in layers {
                var path = Path()
                let steps = 36
                for i in 0...steps {
                    let normX = Double(i) / Double(steps)
                    let x = normX * w
                    let env = pow(sin(.pi * normX), 1.6)
                    let wave = sin(normX * .pi * 2.0 * layer.freq + t * layer.speed + layer.phase)
                    let harmonic = 0.35 * sin(normX * .pi * 4.0 * layer.freq - t * layer.speed * 0.7)
                    let y = midY + (wave + harmonic) * (size.height * 0.38) * max(0.24, amp) * layer.scale * env
                    if i == 0 {
                        path.move(to: CGPoint(x: x, y: y))
                    } else {
                        path.addLine(to: CGPoint(x: x, y: y))
                    }
                }
                let grad = GraphicsContext.Shading.linearGradient(
                    Gradient(colors: layer.colors),
                    startPoint: CGPoint(x: 0, y: midY),
                    endPoint: CGPoint(x: w, y: midY)
                )
                ctx.stroke(path, with: grad, style: StrokeStyle(lineWidth: layer.width, lineCap: .round, lineJoin: .round))
            }
        }
    }

    private func auroraRibbon(t: Double, amp: Double) -> some View {
        Canvas { ctx, size in
            let rect = CGRect(x: 2, y: 3, width: size.width - 4, height: size.height - 6)
            let pill = Path(roundedRect: rect, cornerRadius: rect.height / 2)
            let shift = (t * 0.45).truncatingRemainder(dividingBy: 1.0)
            let colors: [Color] = [
                Color(hue: shift, saturation: 0.85, brightness: 1.0),
                Color(hue: (shift + 0.25).truncatingRemainder(dividingBy: 1.0), saturation: 0.9, brightness: 1.0),
                Color(hue: (shift + 0.55).truncatingRemainder(dividingBy: 1.0), saturation: 0.85, brightness: 1.0),
                Color(hue: (shift + 0.80).truncatingRemainder(dividingBy: 1.0), saturation: 0.9, brightness: 1.0)
            ]
            let grad = GraphicsContext.Shading.linearGradient(
                Gradient(colors: colors),
                startPoint: CGPoint(x: 0, y: 0),
                endPoint: CGPoint(x: size.width, y: size.height)
            )
            ctx.drawLayer { layerCtx in
                layerCtx.addFilter(.blur(radius: 3 + amp * 3))
                layerCtx.stroke(pill, with: grad, lineWidth: 2.4 + amp * 2.5)
            }
            ctx.stroke(pill, with: grad, lineWidth: 1.5 + amp * 1.1)

            let barW = max(12, (size.width - 18) * (0.35 + amp * 0.65))
            let barRect = CGRect(x: (size.width - barW) / 2, y: size.height / 2 - 1.8, width: barW, height: 3.6)
            ctx.fill(Path(roundedRect: barRect, cornerRadius: 1.8), with: grad)
        }
    }

    private func spectrumCanvas(t: Double, amp: Double) -> some View {
        Canvas { ctx, size in
            let count = size.width < 68 ? 9 : 13
            let spacing: CGFloat = 2.5
            let barW = max(2.0, min(3.2, (size.width - CGFloat(count - 1) * spacing) / CGFloat(count)))
            let totalW = CGFloat(count) * barW + CGFloat(count - 1) * spacing
            let startX = (size.width - totalW) / 2
            let mid = Double(count - 1) / 2.0

            for i in 0..<count {
                let normDist = abs(Double(i) - mid) / max(mid, 1.0)
                let env = max(0.24, cos(normDist * .pi * 0.48))
                let rawVal: Double
                if isDemo || isTranscribing {
                    rawVal = (0.28 + 0.72 * abs(sin(t * 5.2 + Double(i) * 0.6))) * amp * env
                } else {
                    let idx = min(bars.count - 1, i * max(1, bars.count / max(1, count)))
                    let stored = bars.isEmpty ? amp : bars[idx]
                    let micro = 0.08 * sin(t * 7.0 + Double(i) * 0.9)
                    rawVal = min(1.0, max(0.16, (stored + micro) * env))
                }
                let h = max(3.5, CGFloat(rawVal) * (size.height - 3))
                let x = startX + CGFloat(i) * (barW + spacing)
                let y = (size.height - h) / 2
                let rect = CGRect(x: x, y: y, width: barW, height: h)
                let color: Color = rawVal > 0.68
                    ? Color(red: 0.98, green: 0.46, blue: 0.62)
                    : (rawVal > 0.42 ? Color(red: 0.54, green: 0.56, blue: 1.0) : Color.cyan)
                ctx.fill(Path(roundedRect: rect, cornerRadius: barW / 2), with: .color(color.opacity(0.92)))
            }
        }
    }

    private func pulseCanvas(t: Double, amp: Double) -> some View {
        Canvas { ctx, size in
            let center = CGPoint(x: size.width / 2, y: size.height / 2)
            let maxR = min(size.width, size.height) * 0.48

            for ring in 0..<3 {
                let phase = (t * 1.15 + Double(ring) / 3.0).truncatingRemainder(dividingBy: 1.0)
                let r = maxR * (0.28 + phase * (0.55 + amp * 0.35))
                let alpha = (1.0 - phase) * (0.35 + amp * 0.45)
                let ringRect = CGRect(x: center.x - r, y: center.y - r, width: r * 2, height: r * 2)
                ctx.stroke(Path(ellipseIn: ringRect), with: .color(Color.cyan.opacity(alpha)), lineWidth: 1.4)
            }

            let coreR = max(3.8, maxR * (0.28 + amp * 0.24))
            let coreRect = CGRect(x: center.x - coreR, y: center.y - coreR, width: coreR * 2, height: coreR * 2)
            let grad = GraphicsContext.Shading.radialGradient(
                Gradient(colors: [Color.white, Color.cyan, Color.indigo]),
                center: center,
                startRadius: 0,
                endRadius: coreR * 1.2
            )
            ctx.fill(Path(ellipseIn: coreRect), with: grad)

            let wings = size.width < 68 ? 2 : 3
            for side in [-1.0, 1.0] {
                for idx in 1...wings {
                    let dx = side * (coreR + Double(idx) * 8.5)
                    let wave = 0.5 + 0.5 * sin(t * 5.0 - Double(idx) * 0.7)
                    let dotR = max(1.3, 2.2 * (0.4 + amp * 0.6) * wave)
                    let pt = CGRect(x: center.x + dx - dotR, y: center.y - dotR, width: dotR * 2, height: dotR * 2)
                    ctx.fill(Path(ellipseIn: pt), with: .color(Color.cyan.opacity(0.35 + amp * 0.45)))
                }
            }
        }
    }

    private func dotsCanvas(t: Double, amp: Double) -> some View {
        Canvas { ctx, size in
            let count = size.width < 68 ? 5 : 7
            let spacing: CGFloat = size.width < 68 ? 8.5 : 10.0
            let totalW = CGFloat(count - 1) * spacing
            let startX = (size.width - totalW) / 2
            let midY = size.height / 2

            for i in 0..<count {
                let wave = sin(t * 5.6 - Double(i) * 0.62)
                let offsetY = wave * (size.height * 0.28) * max(0.28, amp)
                let radius: CGFloat = 2.4 + CGFloat(max(0, wave)) * CGFloat(amp) * 1.3
                let cx = startX + CGFloat(i) * spacing
                let cy = midY + offsetY
                let rect = CGRect(x: cx - radius, y: cy - radius, width: radius * 2, height: radius * 2)
                let hue = 0.54 + Double(i) * 0.04
                ctx.fill(Path(ellipseIn: rect), with: .color(Color(hue: hue, saturation: 0.75, brightness: 1.0)))
            }
        }
    }
}

private struct RecordingHUDContentView: View {
    @ObservedObject var viewModel: HUDViewModel

    var body: some View {
        Group {
            switch viewModel.state {
            case .hidden:
                EmptyView()
            default:
                if viewModel.position == .notch && viewModel.hasPhysicalNotch {
                    notchWingsBar
                } else if viewModel.position == .notch {
                    compactTopNotchlessBar
                } else {
                    floatingCapsuleBar
                }
            }
        }
        .fixedSize()
    }

    /// Expands HORIZONTALLY to the left & right of the physical MacBook Pro notch at the EXACT notch height!
    private var notchWingsBar: some View {
        let h = max(30, viewModel.notchHeight)
        let wingW: CGFloat = 78
        let shape = UnevenRoundedRectangle(
            topLeadingRadius: 0,
            bottomLeadingRadius: 12,
            bottomTrailingRadius: 12,
            topTrailingRadius: 0,
            style: .continuous
        )

        return HStack(spacing: 0) {
            // Left wing
            HStack(spacing: 6) {
                notchLeftContent
            }
            .frame(width: wingW, height: h)
            .padding(.leading, 8)

            // Physical camera notch area (black seamless bridge)
            Color.clear
                .frame(width: viewModel.notchWidth, height: h)

            // Right wing
            HStack(spacing: 5) {
                notchRightContent
            }
            .frame(width: wingW, height: h)
            .padding(.trailing, 8)
        }
        .background(Color.black, in: shape)
        .overlay(
            shape.strokeBorder(
                LinearGradient(
                    colors: [Color.white.opacity(0.0), Color.white.opacity(0.12)],
                    startPoint: .top,
                    endPoint: .bottom
                ),
                lineWidth: 0.6
            )
        )
    }

    @ViewBuilder
    private var notchLeftContent: some View {
        switch viewModel.state {
        case .recording:
            Circle()
                .fill(Color.red)
                .frame(width: 6, height: 6)
                .shadow(color: .red.opacity(0.85), radius: 3)
            VoiceAnimationView(
                style: viewModel.style,
                level: viewModel.level,
                bars: viewModel.bars,
                isTranscribing: false,
                isDemo: false
            )
            .frame(width: 56, height: 18)

        case .transcribing:
            VoiceAnimationView(
                style: viewModel.style,
                level: 0.4,
                bars: viewModel.bars,
                isTranscribing: true,
                isDemo: false
            )
            .frame(width: 58, height: 16)

        case .pasted:
            Image(systemName: "checkmark.circle.fill")
                .font(.system(size: 13))
                .foregroundStyle(Color.green)

        case .copied:
            Image(systemName: "doc.on.clipboard.fill")
                .font(.system(size: 12))
                .foregroundStyle(Color.blue)

        case .cancelled:
            Image(systemName: "xmark.circle.fill")
                .font(.system(size: 12))
                .foregroundStyle(Color.secondary)

        case .error:
            Image(systemName: "exclamationmark.triangle.fill")
                .font(.system(size: 12))
                .foregroundStyle(Color.orange)

        case .hidden:
            EmptyView()
        }
    }

    @ViewBuilder
    private var notchRightContent: some View {
        switch viewModel.state {
        case .recording(_, let duration, _):
            Text(formatDuration(duration))
                .font(.system(size: 11, weight: .medium, design: .monospaced))
                .foregroundStyle(.white.opacity(0.85))
            Text("Esc")
                .font(.system(size: 9, weight: .medium))
                .foregroundStyle(.white.opacity(0.42))
                .padding(.horizontal, 4)
                .padding(.vertical, 1.5)
                .background(Color.white.opacity(0.10), in: RoundedRectangle(cornerRadius: 3))

        case .transcribing:
            Text("Думаю…")
                .font(.system(size: 11, weight: .medium))
                .foregroundStyle(.white.opacity(0.88))

        case .pasted:
            Text("Вставлено")
                .font(.system(size: 11, weight: .medium))
                .foregroundStyle(.white.opacity(0.9))

        case .copied:
            Text("Скопиров.")
                .font(.system(size: 11, weight: .medium))
                .foregroundStyle(.white.opacity(0.9))

        case .cancelled:
            Text("Отменено")
                .font(.system(size: 11, weight: .medium))
                .foregroundStyle(.white.opacity(0.75))

        case .error:
            Text("Ошибка")
                .font(.system(size: 11, weight: .medium))
                .foregroundStyle(Color.orange)

        case .hidden:
            EmptyView()
        }
    }

    /// Compact slim top island for displays without a physical notch
    private var compactTopNotchlessBar: some View {
        let shape = UnevenRoundedRectangle(
            topLeadingRadius: 0,
            bottomLeadingRadius: 12,
            bottomTrailingRadius: 12,
            topTrailingRadius: 0,
            style: .continuous
        )
        return compactInlineContent
            .padding(.horizontal, 14)
            .padding(.vertical, 6)
            .background(Color.black, in: shape)
            .overlay(shape.strokeBorder(Color.white.opacity(0.12), lineWidth: 0.6))
    }

    /// Sleek compact floating capsule for "Сверху" and "Снизу"
    private var floatingCapsuleBar: some View {
        compactInlineContent
            .padding(.horizontal, 13)
            .padding(.vertical, 7)
            .background(
                Capsule()
                    .fill(Color(nsColor: NSColor(calibratedWhite: 0.08, alpha: 0.92)))
                    .overlay(Capsule().strokeBorder(Color.white.opacity(0.14), lineWidth: 0.8))
                    .shadow(color: .black.opacity(0.35), radius: 10, y: 4)
            )
            .padding(8)
    }

    @ViewBuilder
    private var compactInlineContent: some View {
        switch viewModel.state {
        case .hidden:
            EmptyView()

        case .recording(_, let duration, _):
            HStack(spacing: 9) {
                Circle()
                    .fill(Color.red)
                    .frame(width: 7, height: 7)
                    .shadow(color: .red.opacity(0.85), radius: 4)

                VoiceAnimationView(
                    style: viewModel.style,
                    level: viewModel.level,
                    bars: viewModel.bars,
                    isTranscribing: false,
                    isDemo: false
                )
                .frame(width: 82, height: 18)

                Text(formatDuration(duration))
                    .font(.system(size: 11, weight: .medium, design: .monospaced))
                    .foregroundStyle(.white.opacity(0.85))
                    .frame(minWidth: 28, alignment: .trailing)

                Text("Esc")
                    .font(.system(size: 9.5, weight: .medium))
                    .foregroundStyle(.white.opacity(0.45))
                    .padding(.horizontal, 4)
                    .padding(.vertical, 1.5)
                    .background(Color.white.opacity(0.10), in: RoundedRectangle(cornerRadius: 3.5))
            }

        case .transcribing:
            HStack(spacing: 8) {
                VoiceAnimationView(
                    style: viewModel.style,
                    level: 0.4,
                    bars: viewModel.bars,
                    isTranscribing: true,
                    isDemo: false
                )
                .frame(width: 52, height: 16)
                Text("Распознаю…")
                    .font(.system(size: 11.5, weight: .medium))
                    .foregroundStyle(.white)
            }

        case .pasted(let preview):
            HStack(spacing: 7) {
                Image(systemName: "checkmark.circle.fill")
                    .font(.system(size: 12))
                    .foregroundStyle(Color.green)
                Text(preview.isEmpty ? "Вставлено" : preview)
                    .font(.system(size: 11.5, weight: .medium))
                    .foregroundStyle(.white)
                    .lineLimit(1)
                    .truncationMode(.tail)
                    .frame(maxWidth: 210, alignment: .leading)
            }

        case .copied(let preview):
            HStack(spacing: 7) {
                Image(systemName: "doc.on.clipboard.fill")
                    .font(.system(size: 12))
                    .foregroundStyle(Color.blue)
                Text(preview.isEmpty ? "Скопировано" : "Скопировано: \(preview)")
                    .font(.system(size: 11.5, weight: .medium))
                    .foregroundStyle(.white)
                    .lineLimit(1)
                    .truncationMode(.tail)
                    .frame(maxWidth: 220, alignment: .leading)
            }

        case .cancelled:
            HStack(spacing: 6) {
                Image(systemName: "xmark.circle.fill")
                    .font(.system(size: 12))
                    .foregroundStyle(Color.secondary)
                Text("Отменено")
                    .font(.system(size: 11.5, weight: .medium))
                    .foregroundStyle(.white.opacity(0.85))
            }

        case .error(let message):
            HStack(spacing: 6) {
                Image(systemName: "exclamationmark.triangle.fill")
                    .font(.system(size: 12))
                    .foregroundStyle(Color.orange)
                Text(message)
                    .font(.system(size: 11.5, weight: .medium))
                    .foregroundStyle(.white)
                    .lineLimit(2)
                    .frame(maxWidth: 240, alignment: .leading)
            }
        }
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

    func configure(position: HUDPosition, style: HUDAnimationStyle) {
        viewModel.position = position
        viewModel.style = style
        if position == .off {
            hideImmediately()
        }
    }

    private func ensurePanel() {
        if panel != nil { return }

        let content = RecordingHUDContentView(viewModel: viewModel)
        let hosting = NSHostingView(rootView: content)
        let p = NSPanel(
            contentRect: NSRect(x: 0, y: 0, width: 320, height: 38),
            styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered,
            defer: false
        )
        p.isOpaque = false
        p.backgroundColor = .clear
        p.hasShadow = false
        p.ignoresMouseEvents = true
        p.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
        p.contentView = hosting

        self.hostingView = hosting
        self.panel = p
    }

    func showRecording(level: Float, durationSec: Double, hotkeyHint: String) {
        guard viewModel.position != .off else { return }
        hideWorkItem?.cancel()
        ensurePanel()
        viewModel.updateRecording(level: level, durationSec: durationSec, hotkeyHint: hotkeyHint)
        repositionAndOrderFront()
    }

    func showTranscribing() {
        guard viewModel.position != .off else { return }
        hideWorkItem?.cancel()
        ensurePanel()
        viewModel.state = .transcribing
        repositionAndOrderFront()
    }

    func showResult(pasted: Bool, preview: String) {
        guard viewModel.position != .off else { return }
        hideWorkItem?.cancel()
        ensurePanel()
        viewModel.state = pasted ? .pasted(preview: preview) : .copied(preview: preview)
        repositionAndOrderFront()
        scheduleHide(after: 1.25)
    }

    func showCancelled() {
        guard viewModel.position != .off else { return }
        hideWorkItem?.cancel()
        ensurePanel()
        viewModel.state = .cancelled
        repositionAndOrderFront()
        scheduleHide(after: 0.85)
    }

    func showError(_ message: String) {
        guard viewModel.position != .off else { return }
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
        let screen = NSScreen.main ?? NSScreen.screens.first
        if let screen {
            let safeTop = screen.safeAreaInsets.top
            var detectedWidth: CGFloat = 0
            if safeTop > 0,
               let leftArea = screen.auxiliaryTopLeftArea,
               let rightArea = screen.auxiliaryTopRightArea {
                let gap = screen.frame.width - leftArea.width - rightArea.width
                if gap > 60 && gap < 400 {
                    detectedWidth = gap
                }
            }
            if abs(viewModel.notchHeight - safeTop) > 0.5 {
                viewModel.notchHeight = safeTop
            }
            if abs(viewModel.notchWidth - detectedWidth) > 0.5 {
                viewModel.notchWidth = detectedWidth
            }
        }

        panel.level = (viewModel.position == .notch)
            ? NSWindow.Level(rawValue: Int(CGWindowLevelForKey(.mainMenuWindow)) + 3)
            : .statusBar

        hostingView.layoutSubtreeIfNeeded()
        let size = hostingView.fittingSize
        if let screen {
            let x = screen.frame.midX - size.width / 2
            let y: CGFloat
            switch viewModel.position {
            case .notch:
                y = screen.frame.maxY - size.height
            case .top:
                y = screen.visibleFrame.maxY - size.height - 4
            case .bottom:
                y = screen.visibleFrame.minY + 12
            case .off:
                return
            }
            panel.setFrame(NSRect(x: x, y: y, width: max(size.width, 120), height: max(size.height, 28)), display: true)
        }
        panel.orderFrontRegardless()
    }
}
