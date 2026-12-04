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
    @Published var notchTopInset: CGFloat = 0

    func updateRecording(level: Float, durationSec: Double, hotkeyHint: String) {
        let clamped = Double(min(1.0, max(0.08, level)))
        self.level = clamped
        state = .recording(level: level, durationSec: durationSec, hotkeyHint: hotkeyHint)

        // Symmetric spectrum update: center responds strongest, ripples outward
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
                (4.6, 2.2, 0.0, 1.00, [Color.cyan, Color.blue, Color.purple], 2.6),
                (3.4, 3.1, 1.7, 0.72, [Color.mint.opacity(0.85), Color.cyan.opacity(0.9), Color.indigo], 2.0),
                (5.8, 1.6, 3.1, 0.55, [Color.pink.opacity(0.7), Color.purple.opacity(0.85), Color.cyan.opacity(0.8)], 1.6)
            ]

            for layer in layers {
                var path = Path()
                let steps = 44
                for i in 0...steps {
                    let normX = Double(i) / Double(steps)
                    let x = normX * w
                    // Hann window so the wave smoothly tapers to zero at both ends
                    let env = pow(sin(.pi * normX), 1.6)
                    let wave = sin(normX * .pi * 2.0 * layer.freq + t * layer.speed + layer.phase)
                    let harmonic = 0.35 * sin(normX * .pi * 4.0 * layer.freq - t * layer.speed * 0.7)
                    let y = midY + (wave + harmonic) * (size.height * 0.34) * max(0.22, amp) * layer.scale * env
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
            let rect = CGRect(x: 2, y: 4, width: size.width - 4, height: size.height - 8)
            let pill = Path(roundedRect: rect, cornerRadius: rect.height / 2)
            let shift = (t * 0.45).truncatingRemainder(dividingBy: 1.0)
            let colors: [Color] = [
                Color(hue: shift, saturation: 0.85, brightness: 1.0),
                Color(hue: (shift + 0.22).truncatingRemainder(dividingBy: 1.0), saturation: 0.9, brightness: 1.0),
                Color(hue: (shift + 0.48).truncatingRemainder(dividingBy: 1.0), saturation: 0.85, brightness: 1.0),
                Color(hue: (shift + 0.72).truncatingRemainder(dividingBy: 1.0), saturation: 0.9, brightness: 1.0)
            ]
            let grad = GraphicsContext.Shading.linearGradient(
                Gradient(colors: colors),
                startPoint: CGPoint(x: 0, y: 0),
                endPoint: CGPoint(x: size.width, y: size.height)
            )
            // Soft outer glow
            ctx.drawLayer { layerCtx in
                layerCtx.addFilter(.blur(radius: 4 + amp * 4))
                layerCtx.stroke(pill, with: grad, lineWidth: 3.0 + amp * 3.5)
            }
            // Crisp inner neon edge
            ctx.stroke(pill, with: grad, lineWidth: 1.8 + amp * 1.4)

            // Inner breathing shimmer bar
            let barW = max(18, (size.width - 28) * (0.35 + amp * 0.65))
            let barRect = CGRect(x: (size.width - barW) / 2, y: size.height / 2 - 2.2, width: barW, height: 4.4)
            let barPath = Path(roundedRect: barRect, cornerRadius: 2.2)
            ctx.fill(barPath, with: grad)
        }
    }

    private func spectrumCanvas(t: Double, amp: Double) -> some View {
        Canvas { ctx, size in
            let count = 15
            let spacing: CGFloat = 3.0
            let barW = max(2.2, (size.width - CGFloat(count - 1) * spacing) / CGFloat(count))
            let totalW = CGFloat(count) * barW + CGFloat(count - 1) * spacing
            let startX = (size.width - totalW) / 2
            let mid = Double(count - 1) / 2.0

            for i in 0..<count {
                let normDist = abs(Double(i) - mid) / max(mid, 1.0)
                let env = max(0.22, cos(normDist * .pi * 0.48))
                let rawVal: Double
                if isDemo || isTranscribing {
                    rawVal = (0.28 + 0.72 * abs(sin(t * 5.2 + Double(i) * 0.55))) * amp * env
                } else {
                    let stored = i < bars.count ? bars[i] : amp
                    let micro = 0.08 * sin(t * 7.0 + Double(i) * 0.9)
                    rawVal = min(1.0, max(0.14, (stored + micro) * env))
                }
                let h = max(4.0, CGFloat(rawVal) * (size.height - 4))
                let x = startX + CGFloat(i) * (barW + spacing)
                let y = (size.height - h) / 2
                let rect = CGRect(x: x, y: y, width: barW, height: h)
                let path = Path(roundedRect: rect, cornerRadius: barW / 2)

                let color: Color = rawVal > 0.68
                    ? Color(red: 0.98, green: 0.46, blue: 0.62)
                    : (rawVal > 0.42 ? Color(red: 0.54, green: 0.56, blue: 1.0) : Color.cyan)
                ctx.fill(path, with: .color(color.opacity(0.92)))
            }
        }
    }

    private func pulseCanvas(t: Double, amp: Double) -> some View {
        Canvas { ctx, size in
            let center = CGPoint(x: size.width / 2, y: size.height / 2)
            let maxR = min(size.width, size.height) * 0.48

            // Expanding rings
            for ring in 0..<3 {
                let phase = (t * 1.15 + Double(ring) / 3.0).truncatingRemainder(dividingBy: 1.0)
                let r = maxR * (0.28 + phase * (0.55 + amp * 0.35))
                let alpha = (1.0 - phase) * (0.35 + amp * 0.45)
                let ringRect = CGRect(x: center.x - r, y: center.y - r, width: r * 2, height: r * 2)
                ctx.stroke(
                    Path(ellipseIn: ringRect),
                    with: .color(Color.cyan.opacity(alpha)),
                    lineWidth: 1.6
                )
            }

            // Glowing core orb
            let coreR = max(5.0, maxR * (0.28 + amp * 0.24))
            let coreRect = CGRect(x: center.x - coreR, y: center.y - coreR, width: coreR * 2, height: coreR * 2)
            let grad = GraphicsContext.Shading.radialGradient(
                Gradient(colors: [Color.white, Color.cyan, Color.indigo]),
                center: center,
                startRadius: 0,
                endRadius: coreR * 1.2
            )
            ctx.fill(Path(ellipseIn: coreRect), with: grad)

            // Side subtle glow wings so wide pills feel balanced
            for side in [-1.0, 1.0] {
                for idx in 1...3 {
                    let dx = side * (coreR + Double(idx) * 11.0)
                    let wave = 0.5 + 0.5 * sin(t * 5.0 - Double(idx) * 0.7)
                    let dotR = max(1.6, 2.8 * (0.4 + amp * 0.6) * wave)
                    let pt = CGRect(x: center.x + dx - dotR, y: center.y - dotR, width: dotR * 2, height: dotR * 2)
                    ctx.fill(Path(ellipseIn: pt), with: .color(Color.cyan.opacity(0.35 + amp * 0.45)))
                }
            }
        }
    }

    private func dotsCanvas(t: Double, amp: Double) -> some View {
        Canvas { ctx, size in
            let count = 7
            let spacing: CGFloat = 10.5
            let totalW = CGFloat(count - 1) * spacing
            let startX = (size.width - totalW) / 2
            let midY = size.height / 2

            for i in 0..<count {
                let wave = sin(t * 5.6 - Double(i) * 0.62)
                let offsetY = wave * (size.height * 0.27) * max(0.28, amp)
                let radius: CGFloat = 3.1 + CGFloat(max(0, wave)) * CGFloat(amp) * 1.6
                let cx = startX + CGFloat(i) * spacing
                let cy = midY + offsetY
                let rect = CGRect(x: cx - radius, y: cy - radius, width: radius * 2, height: radius * 2)
                let hue = 0.54 + Double(i) * 0.035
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

            case .recording(_, let duration, _):
                hudContainer {
                    HStack(spacing: 12) {
                        Circle()
                            .fill(Color.red)
                            .frame(width: 8, height: 8)
                            .shadow(color: .red.opacity(0.85), radius: 5)

                        VoiceAnimationView(
                            style: viewModel.style,
                            level: viewModel.level,
                            bars: viewModel.bars,
                            isTranscribing: false,
                            isDemo: false
                        )
                        .frame(width: 118, height: 24)

                        Text(formatDuration(duration))
                            .font(.system(size: 12, weight: .medium, design: .monospaced))
                            .foregroundStyle(.white.opacity(0.85))
                            .frame(minWidth: 32, alignment: .trailing)

                        Text("Esc")
                            .font(.system(size: 10, weight: .medium))
                            .foregroundStyle(.white.opacity(0.45))
                            .padding(.horizontal, 5)
                            .padding(.vertical, 2)
                            .background(Color.white.opacity(0.10), in: RoundedRectangle(cornerRadius: 4))
                    }
                }

            case .transcribing:
                hudContainer {
                    HStack(spacing: 10) {
                        VoiceAnimationView(
                            style: viewModel.style,
                            level: 0.4,
                            bars: viewModel.bars,
                            isTranscribing: true,
                            isDemo: false
                        )
                        .frame(width: 64, height: 20)

                        Text("Распознаю…")
                            .font(.system(size: 12.5, weight: .medium))
                            .foregroundStyle(.white)
                    }
                }

            case .pasted(let preview):
                hudContainer {
                    HStack(spacing: 8) {
                        Image(systemName: "checkmark.circle.fill")
                            .foregroundStyle(Color.green)
                        Text(preview.isEmpty ? "Вставлено" : preview)
                            .font(.system(size: 12, weight: .medium))
                            .foregroundStyle(.white)
                            .lineLimit(1)
                            .truncationMode(.tail)
                            .frame(maxWidth: 230, alignment: .leading)
                    }
                }

            case .copied(let preview):
                hudContainer {
                    HStack(spacing: 8) {
                        Image(systemName: "doc.on.clipboard.fill")
                            .foregroundStyle(Color.blue)
                        Text(preview.isEmpty ? "Скопировано" : "Скопировано: \(preview)")
                            .font(.system(size: 12, weight: .medium))
                            .foregroundStyle(.white)
                            .lineLimit(1)
                            .truncationMode(.tail)
                            .frame(maxWidth: 250, alignment: .leading)
                    }
                }

            case .cancelled:
                hudContainer {
                    HStack(spacing: 8) {
                        Image(systemName: "xmark.circle.fill")
                            .foregroundStyle(Color.secondary)
                        Text("Отменено")
                            .font(.system(size: 12, weight: .medium))
                            .foregroundStyle(.white.opacity(0.85))
                    }
                }

            case .error(let message):
                hudContainer {
                    HStack(spacing: 8) {
                        Image(systemName: "exclamationmark.triangle.fill")
                            .foregroundStyle(Color.orange)
                        Text(message)
                            .font(.system(size: 12, weight: .medium))
                            .foregroundStyle(.white)
                            .lineLimit(2)
                            .frame(maxWidth: 260, alignment: .leading)
                    }
                }
            }
        }
        .fixedSize()
    }

    @ViewBuilder
    private func hudContainer<Content: View>(@ViewBuilder content: () -> Content) -> some View {
        if viewModel.position == .notch {
            let topPad = max(6, viewModel.notchTopInset)
            let shape = UnevenRoundedRectangle(
                topLeadingRadius: 0,
                bottomLeadingRadius: 18,
                bottomTrailingRadius: 18,
                topTrailingRadius: 0,
                style: .continuous
            )
            VStack(spacing: 0) {
                Color.clear.frame(height: topPad)
                content()
                    .padding(.horizontal, 18)
                    .padding(.bottom, 10)
                    .padding(.top, 4)
            }
            .frame(minWidth: 240)
            .background(Color.black, in: shape)
            .overlay(
                shape.strokeBorder(
                    LinearGradient(
                        colors: [Color.white.opacity(0.02), Color.white.opacity(0.16)],
                        startPoint: .top,
                        endPoint: .bottom
                    ),
                    lineWidth: 0.8
                )
            )
            .shadow(color: .black.opacity(0.45), radius: 14, y: 6)
            .padding(.horizontal, 12)
            .padding(.bottom, 12)
        } else {
            content()
                .padding(.horizontal, 16)
                .padding(.vertical, 10)
                .background(
                    Capsule()
                        .fill(Color(nsColor: NSColor(calibratedWhite: 0.08, alpha: 0.92)))
                        .overlay(
                            Capsule()
                                .strokeBorder(Color.white.opacity(0.15), lineWidth: 1)
                        )
                        .shadow(color: .black.opacity(0.38), radius: 14, y: 6)
                )
                .padding(10)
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
            contentRect: NSRect(x: 0, y: 0, width: 280, height: 64),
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
        scheduleHide(after: 1.35)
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
            if abs(viewModel.notchTopInset - safeTop) > 0.5 {
                viewModel.notchTopInset = safeTop
            }
        }

        // Above the menu bar when anchored to the MacBook notch; standard statusBar level otherwise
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
                // Flush with the very top edge of the display so the island grows out of the notch
                y = screen.frame.maxY - size.height
            case .top:
                y = screen.visibleFrame.maxY - size.height - 6
            case .bottom:
                y = screen.visibleFrame.minY + 14
            case .off:
                return
            }
            panel.setFrame(NSRect(x: x, y: y, width: max(size.width, 140), height: max(size.height, 44)), display: true)
        }
        panel.orderFrontRegardless()
    }
}
