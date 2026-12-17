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
    @Published var style: HUDAnimationStyle = .dotScope
    @Published var level: Double = 0.2
    @Published var bars: [Double] = Array(repeating: 0.14, count: 21)
    @Published var notchHeight: CGFloat = 0
    @Published var notchWidth: CGFloat = 0
    @Published var liveText: String = ""

    var hasPhysicalNotch: Bool {
        notchHeight > 0 && notchWidth > 60
    }

    func updateRecording(level: Float, durationSec: Double, hotkeyHint: String) {
        let clamped = Double(min(1.0, max(0.06, level)))
        self.level = self.level * 0.35 + clamped * 0.65
        state = .recording(level: level, durationSec: durationSec, hotkeyHint: hotkeyHint)

        var next = bars
        let mid = next.count / 2
        for i in 0..<next.count {
            let dist = abs(i - mid)
            if dist == 0 {
                next[i] = next[i] * 0.30 + self.level * 0.70
            } else {
                let neighbor = i < mid ? bars[i + 1] : bars[i - 1]
                let envelope = max(0.18, 1.0 - Double(dist) * 0.085)
                next[i] = next[i] * 0.42 + neighbor * 0.58 * envelope
            }
        }
        bars = next
    }

    func resetBars() {
        level = 0.14
        bars = Array(repeating: 0.14, count: 21)
        liveText = ""
    }
}

/// High-craft 60fps luminous visualizers with additive glow and curated Apple-inspired palettes.
struct VoiceAnimationView: View {
    let style: HUDAnimationStyle
    let level: Double
    let bars: [Double]
    let isTranscribing: Bool
    let isDemo: Bool

    var body: some View {
        TimelineView(.animation(minimumInterval: 1.0 / 60.0)) { timeline in
            let t = timeline.date.timeIntervalSinceReferenceDate
            let amp: Double = isDemo
                ? (0.36 + 0.48 * pow(abs(sin(t * 2.1)), 1.3) * (0.65 + 0.35 * sin(t * 5.7)))
                : (isTranscribing ? (0.32 + 0.18 * sin(t * 4.5)) : max(0.14, level))

            switch style {
            case .dotScope:
                dictatorDotScope(t: t, amp: amp)
            case .flow:
                siriLiquidFlow(t: t, amp: amp)
            case .aurora:
                appleAuroraGlow(t: t, amp: amp)
            case .spectrum:
                iosSpectrum(t: t, amp: amp)
            case .pulse:
                liquidPulse(t: t, amp: amp)
            case .dots:
                luminousSweep(t: t, amp: amp)
            }
        }
    }

    /// 0. Telegram Dictator inspired 43x9 luminous phosphor dot-matrix oscilloscope (MIT)
    private func dictatorDotScope(t: Double, amp: Double) -> some View {
        Canvas { ctx, size in
            drawDotScope(ctx: &ctx, size: size, t: t, amp: amp)
        }
    }

    private func drawDotScope(ctx: inout GraphicsContext, size: CGSize, t: Double, amp: Double) {
        let cols: Int = size.width < 110 ? 29 : 43
        let rows: Int = 9
        let pitchX: CGFloat = size.width / CGFloat(cols + 1)
        let pitchY: CGFloat = size.height / CGFloat(rows + 1)
        let pitch: CGFloat = min(pitchX, pitchY)
        let totalW: CGFloat = CGFloat(cols - 1) * pitch
        let totalH: CGFloat = CGFloat(rows - 1) * pitch
        let startX: CGFloat = (size.width - totalW) * 0.5
        let startY: CGFloat = (size.height - totalH) * 0.5
        let midRow: Double = Double(rows - 1) * 0.5
        let halfRow: Double = midRow - 0.4
        let tau: Double = Double.pi * 2.0

        let baseR: Double = isTranscribing ? 0.70 : 0.86
        let baseG: Double = isTranscribing ? 0.78 : 0.83
        let baseB: Double = isTranscribing ? 0.90 : 0.77
        let coreR: Double = isTranscribing ? 0.92 : 0.98
        let coreG: Double = isTranscribing ? 0.95 : 0.96
        let coreB: Double = isTranscribing ? 1.00 : 0.92

        let breath: Double = 0.5 + 0.5 * sin(t * tau / 5.5)
        let sweepX: Double = (t * 1.15).truncatingRemainder(dividingBy: 1.4) - 0.2
        let trailSteps: Int = 4
        let trailDt: Double = 0.055

        for i in 0..<cols {
            let xn: Double = Double(i) / Double(max(1, cols - 1))
            let own: Double = abs(xn - 0.5) * 2.0
            let edgeL: Double = min(1.0, max(0.0, xn / 0.14))
            let edgeR: Double = min(1.0, max(0.0, (1.0 - xn) / 0.14))
            let edgeRaw: Double = edgeL * edgeR
            let ends: Double = edgeRaw * edgeRaw * (3.0 - 2.0 * edgeRaw)
            let reach: Double = 1.0 - 0.62 * own * own

            for j in 0..<rows {
                let rowNorm: Double = abs(Double(j) - midRow) / max(midRow, 1.0)
                let (power, fresh) = computeDotScopeCell(
                    xn: xn,
                    own: own,
                    ends: ends,
                    reach: reach,
                    row: Double(j),
                    midRow: midRow,
                    halfRow: halfRow,
                    t: t,
                    amp: amp,
                    breath: breath,
                    sweepX: sweepX,
                    trailSteps: trailSteps,
                    trailDt: trailDt
                )

                let floorAlpha: Double = 0.075 * (1.0 - 0.65 * rowNorm * rowNorm)
                let alpha: Double = floorAlpha + (0.96 - floorAlpha) * pow(power, 0.85 * (1.35 - 0.35 * fresh))
                let dotR: CGFloat = CGFloat(0.24 + 0.17 * pow(power, 0.6)) * pitch
                let coreMix: Double = min(0.92, power * power * 1.1) * (0.3 + 0.7 * fresh)

                let rCol: Double = baseR + (coreR - baseR) * coreMix
                let gCol: Double = baseG + (coreG - baseG) * coreMix
                let bCol: Double = baseB + (coreB - baseB) * coreMix
                let dotColor = Color(red: rCol, green: gCol, blue: bCol)

                let cx: CGFloat = startX + CGFloat(i) * pitch
                let cy: CGFloat = startY + CGFloat(j) * pitch

                if power > 0.10 {
                    let haloR: CGFloat = dotR * 2.0
                    let haloRect = CGRect(x: cx - haloR, y: cy - haloR, width: haloR * 2, height: haloR * 2)
                    ctx.fill(Path(ellipseIn: haloRect), with: .color(dotColor.opacity(0.16 * power * power)))
                }
                let rect = CGRect(x: cx - dotR, y: cy - dotR, width: dotR * 2, height: dotR * 2)
                ctx.fill(Path(ellipseIn: rect), with: .color(dotColor.opacity(alpha)))
            }
        }
    }

    private func computeDotScopeCell(
        xn: Double,
        own: Double,
        ends: Double,
        reach: Double,
        row: Double,
        midRow: Double,
        halfRow: Double,
        t: Double,
        amp: Double,
        breath: Double,
        sweepX: Double,
        trailSteps: Int,
        trailDt: Double
    ) -> (Double, Double) {
        let tau: Double = Double.pi * 2.0
        var bestLight: Double = 0.0
        var instantLight: Double = 0.0

        for step in 0..<trailSteps {
            let dt: Double = Double(step) * trailDt
            let ts: Double = t - dt
            let decay: Double = exp(-dt / 0.20)
            let delay: Double = own * 0.22
            let waveMod: Double = 0.78 + 0.22 * sin((ts - delay) * 6.4)
            let localAmp: Double = max(0.12, amp * waveMod)
            let carrier: Double = ts * tau * 0.78
            let restScale: Double = isTranscribing ? 0.45 : 1.0
            let rest: Double = (0.52 + 0.32 * breath) * restScale

            for k in 0..<2 {
                let sign: Double = (k == 0) ? 1.0 : -1.0
                let phaseOff: Double = (k == 0) ? 0.2 : 2.5
                let s1: Double = 0.52 * sin(tau * 1.4 * xn - ts * 4.5 + phaseOff)
                let s2: Double = 0.36 * sin(tau * 2.5 * xn - ts * 6.8 + phaseOff * 1.7)
                let s3: Double = 0.22 * sin(tau * 3.9 * xn - ts * 9.2 + phaseOff * 2.3)
                let spread: Double = localAmp * (s1 + s2 + s3)
                let helixAmp: Double = rest + halfRow * 0.58 * localAmp * reach
                let helix: Double = helixAmp * sin(tau * 1.65 * xn - carrier)
                let yArg: Double = (helix + halfRow * 0.68 * spread * reach) / halfRow
                let yOff: Double = halfRow * tanh(yArg) * ends
                let yStrand: Double = midRow - sign * yOff
                let dy: Double = row - yStrand
                let onBeam: Double = exp(-(dy * dy) / 0.34)
                var br: Double = (0.35 + 0.65 * min(localAmp * 1.7, 1.0)) * (0.45 + 0.55 * ends)
                if isTranscribing {
                    let sh: Double = exp(-pow((xn - sweepX) * 4.5, 2.0))
                    br = min(1.25, br * 0.65 + sh * 0.95)
                }
                let lit: Double = onBeam * br * decay
                if step == 0 {
                    instantLight = max(instantLight, lit)
                }
                bestLight = max(bestLight, lit)
            }
        }

        let power: Double = min(1.0, max(0.0, bestLight))
        let fresh: Double = min(1.0, instantLight / max(bestLight, 0.001))
        return (power, fresh)
    }

    /// 1. Siri / Dictator style silky filled additive light waves
    private func siriLiquidFlow(t: Double, amp: Double) -> some View {
        Canvas { ctx, size in
            let w = size.width
            let midY = size.height / 2
            ctx.blendMode = .plusLighter

            let ribbons: [(freq: Double, speed: Double, phase: Double, ampScale: Double, c1: Color, c2: Color, blur: CGFloat)] = [
                (1.6, 3.2, 0.0, 1.00, Color(red: 0.18, green: 0.78, blue: 1.0), Color(red: 0.38, green: 0.42, blue: 1.0), 3.0),
                (2.2, -2.5, 1.4, 0.80, Color(red: 0.56, green: 0.32, blue: 1.0), Color(red: 0.96, green: 0.36, blue: 0.78), 2.5),
                (2.9, 4.1, 2.8, 0.58, Color(red: 0.30, green: 0.96, blue: 0.88), Color(red: 0.25, green: 0.65, blue: 1.0), 1.5)
            ]

            for r in ribbons {
                var fillPath = Path()
                var topPoints: [CGPoint] = []
                var botPoints: [CGPoint] = []
                let steps = 48

                for i in 0...steps {
                    let u = Double(i) / Double(steps)
                    let x = u * w
                    let window = pow(sin(.pi * u), 2.1)
                    let primary = sin(u * .pi * 2.0 * r.freq + t * r.speed + r.phase)
                    let secondary = 0.4 * cos(u * .pi * 3.5 * r.freq - t * r.speed * 0.65)
                    let spread = (size.height * 0.44) * amp * r.ampScale * window * (0.52 + 0.48 * abs(primary + secondary * 0.5))
                    let shiftY = (primary * 0.55 + secondary * 0.25) * (size.height * 0.16) * amp * window
                    topPoints.append(CGPoint(x: x, y: midY + shiftY - spread))
                    botPoints.append(CGPoint(x: x, y: midY + shiftY + spread))
                }

                if let first = topPoints.first {
                    fillPath.move(to: first)
                    for pt in topPoints.dropFirst() { fillPath.addLine(to: pt) }
                    for pt in botPoints.reversed() { fillPath.addLine(to: pt) }
                    fillPath.closeSubpath()
                }

                let grad = GraphicsContext.Shading.linearGradient(
                    Gradient(colors: [r.c1.opacity(0.65), r.c2.opacity(0.65)]),
                    startPoint: CGPoint(x: 0, y: midY),
                    endPoint: CGPoint(x: w, y: midY)
                )

                ctx.drawLayer { layer in
                    layer.addFilter(.blur(radius: r.blur))
                    layer.fill(fillPath, with: grad)
                }

                // Crisp luminous silk crest line
                var crest = Path()
                for (idx, pt) in topPoints.enumerated() {
                    let centerPt = CGPoint(x: pt.x, y: (pt.y + botPoints[idx].y) / 2)
                    if idx == 0 { crest.move(to: centerPt) } else { crest.addLine(to: centerPt) }
                }
                ctx.stroke(crest, with: .color(.white.opacity(0.35 + amp * 0.35)), lineWidth: 0.9)
            }
        }
    }

    /// 2. Apple Intelligence style soft breathing iridescent horizon glow
    private func appleAuroraGlow(t: Double, amp: Double) -> some View {
        Canvas { ctx, size in
            let w = size.width
            let h = size.height
            ctx.blendMode = .plusLighter

            let blobs: [(xBase: Double, speed: Double, phase: Double, color: Color)] = [
                (0.24, 1.3, 0.0, Color(red: 0.20, green: 0.76, blue: 1.0)),
                (0.50, -1.7, 1.2, Color(red: 0.58, green: 0.36, blue: 1.0)),
                (0.76, 1.5, 2.5, Color(red: 0.98, green: 0.42, blue: 0.72)),
                (0.42, 2.1, 4.1, Color(red: 0.25, green: 0.95, blue: 0.85))
            ]

            for b in blobs {
                let cx = w * (b.xBase + 0.16 * sin(t * b.speed + b.phase))
                let cy = h * (0.55 + 0.12 * cos(t * b.speed * 1.2 + b.phase))
                let rx = w * (0.20 + amp * 0.14)
                let ry = h * (0.36 + amp * 0.28)
                let rect = CGRect(x: cx - rx, y: cy - ry, width: rx * 2, height: ry * 2)
                ctx.drawLayer { layer in
                    layer.addFilter(.blur(radius: 7))
                    layer.fill(Path(ellipseIn: rect), with: .color(b.color.opacity(0.52 + amp * 0.35)))
                }
            }

            // Fine glowing glass horizon thread
            let threadY = h * 0.54
            var line = Path()
            line.move(to: CGPoint(x: w * 0.08, y: threadY))
            line.addLine(to: CGPoint(x: w * 0.92, y: threadY))
            let lineGrad = GraphicsContext.Shading.linearGradient(
                Gradient(colors: [
                    .clear,
                    Color(red: 0.45, green: 0.85, blue: 1.0).opacity(0.85),
                    Color.white.opacity(0.95),
                    Color(red: 0.95, green: 0.55, blue: 0.92).opacity(0.85),
                    .clear
                ]),
                startPoint: CGPoint(x: w * 0.08, y: threadY),
                endPoint: CGPoint(x: w * 0.92, y: threadY)
            )
            ctx.stroke(line, with: lineGrad, style: StrokeStyle(lineWidth: 1.4 + amp * 1.2, lineCap: .round))
        }
    }

    /// 3. Ultra-fine iOS Dynamic Island Voice Memos spectrum
    private func iosSpectrum(t: Double, amp: Double) -> some View {
        Canvas { ctx, size in
            let count = size.width < 110 ? 15 : 21
            let spacing: CGFloat = 3.0
            let barW: CGFloat = 2.4
            let totalW = CGFloat(count) * barW + CGFloat(count - 1) * spacing
            let startX = (size.width - totalW) / 2
            let mid = Double(count - 1) / 2.0

            for i in 0..<count {
                let norm = abs(Double(i) - mid) / max(mid, 1.0)
                let bell = pow(cos(norm * .pi * 0.48), 1.35)
                let val: Double
                if isDemo || isTranscribing {
                    let wave = 0.5 + 0.5 * sin(t * 5.8 - Double(i) * 0.48)
                    let harmonic = 0.5 + 0.5 * cos(t * 3.4 + Double(i) * 0.82)
                    val = (0.16 + 0.84 * (wave * 0.6 + harmonic * 0.4) * amp) * bell
                } else {
                    let idx = min(bars.count - 1, i * bars.count / count)
                    let stored = bars.isEmpty ? amp : bars[idx]
                    let micro = 0.07 * sin(t * 8.0 + Double(i) * 0.75)
                    val = min(1.0, max(0.12, (stored + micro) * bell))
                }

                let h = max(3.0, CGFloat(val) * (size.height - 2))
                let x = startX + CGFloat(i) * (barW + spacing)
                let y = (size.height - h) / 2
                let rect = CGRect(x: x, y: y, width: barW, height: h)
                let path = Path(roundedRect: rect, cornerRadius: barW / 2)

                let grad = GraphicsContext.Shading.linearGradient(
                    Gradient(colors: [
                        Color(red: 0.45, green: 0.78, blue: 1.0).opacity(0.85),
                        Color.white.opacity(0.98),
                        Color(red: 0.65, green: 0.52, blue: 1.0).opacity(0.85)
                    ]),
                    startPoint: CGPoint(x: x, y: y),
                    endPoint: CGPoint(x: x, y: y + h)
                )
                ctx.fill(path, with: grad)
            }
        }
    }

    /// 4. Luminous breathing core + soft horizontal energy ripples
    private func liquidPulse(t: Double, amp: Double) -> some View {
        Canvas { ctx, size in
            let center = CGPoint(x: size.width / 2, y: size.height / 2)
            ctx.blendMode = .plusLighter

            // Soft horizontal halo
            let haloW = size.width * (0.34 + amp * 0.46)
            let haloH = size.height * (0.55 + amp * 0.40)
            let haloRect = CGRect(x: center.x - haloW / 2, y: center.y - haloH / 2, width: haloW, height: haloH)
            ctx.drawLayer { layer in
                layer.addFilter(.blur(radius: 6))
                layer.fill(
                    Path(ellipseIn: haloRect),
                    with: .color(Color(red: 0.32, green: 0.62, blue: 1.0).opacity(0.35 + amp * 0.35))
                )
            }

            // Expanding soft elliptical rings
            for ring in 0..<3 {
                let phase = (t * 0.95 + Double(ring) / 3.0).truncatingRemainder(dividingBy: 1.0)
                let rx = size.width * (0.08 + phase * (0.30 + amp * 0.14))
                let ry = size.height * (0.16 + phase * (0.28 + amp * 0.12))
                let alpha = pow(1.0 - phase, 1.5) * (0.30 + amp * 0.45)
                let rect = CGRect(x: center.x - rx, y: center.y - ry, width: rx * 2, height: ry * 2)
                ctx.stroke(
                    Path(ellipseIn: rect),
                    with: .color(Color(red: 0.55, green: 0.85, blue: 1.0).opacity(alpha)),
                    lineWidth: 1.2
                )
            }

            // White-hot glowing center pearl
            let r = 3.5 + amp * 3.8
            let coreRect = CGRect(x: center.x - r, y: center.y - r, width: r * 2, height: r * 2)
            let grad = GraphicsContext.Shading.radialGradient(
                Gradient(colors: [.white, Color(red: 0.45, green: 0.85, blue: 1.0), Color(red: 0.45, green: 0.35, blue: 1.0).opacity(0.0)]),
                center: center,
                startRadius: 0,
                endRadius: r * 1.4
            )
            ctx.fill(Path(ellipseIn: coreRect), with: grad)
        }
    }

    /// 5. Dictator-inspired silky traveling comet / sweep wave
    private func luminousSweep(t: Double, amp: Double) -> some View {
        Canvas { ctx, size in
            let w = size.width
            let midY = size.height / 2
            ctx.blendMode = .plusLighter

            // Subtle base track
            var track = Path()
            track.move(to: CGPoint(x: w * 0.08, y: midY))
            track.addLine(to: CGPoint(x: w * 0.92, y: midY))
            ctx.stroke(track, with: .color(.white.opacity(0.12)), style: StrokeStyle(lineWidth: 2, lineCap: .round))

            // Smooth ping-pong light comet
            let pos = 0.5 + 0.38 * sin(t * 2.8)
            let cx = w * pos
            let glowW = w * (0.22 + amp * 0.24)
            let glowH = max(5.0, size.height * (0.30 + amp * 0.36))
            let glowRect = CGRect(x: cx - glowW / 2, y: midY - glowH / 2, width: glowW, height: glowH)

            ctx.drawLayer { layer in
                layer.addFilter(.blur(radius: 5))
                layer.fill(
                    Path(ellipseIn: glowRect),
                    with: .linearGradient(
                        Gradient(colors: [
                            Color(red: 0.25, green: 0.82, blue: 1.0).opacity(0.85),
                            Color(red: 0.60, green: 0.45, blue: 1.0).opacity(0.85)
                        ]),
                        startPoint: CGPoint(x: glowRect.minX, y: midY),
                        endPoint: CGPoint(x: glowRect.maxX, y: midY)
                    )
                )
            }

            // Crisp bright comet core
            let coreW = glowW * 0.48
            let coreRect = CGRect(x: cx - coreW / 2, y: midY - 1.8, width: coreW, height: 3.6)
            ctx.fill(Path(roundedRect: coreRect, cornerRadius: 1.8), with: .color(.white.opacity(0.95)))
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
                VStack(spacing: 4) {
                    if viewModel.position == .notch {
                        notchDownwardDrop
                    } else {
                        floatingCapsuleBar
                    }
                    if !viewModel.liveText.isEmpty, case .recording = viewModel.state {
                        liveCaptionPill
                    }
                }
            }
        }
        .fixedSize()
    }

    private var liveCaptionPill: some View {
        let display: String = {
            let trimmed = viewModel.liveText.trimmingCharacters(in: .whitespacesAndNewlines)
            if trimmed.count <= 68 { return trimmed }
            return "…" + String(trimmed.suffix(66))
        }()
        return Text(display)
            .font(.system(size: 12, weight: .medium))
            .foregroundStyle(.white.opacity(0.95))
            .lineLimit(1)
            .padding(.horizontal, 12)
            .padding(.vertical, 5)
            .background(
                Capsule()
                    .fill(Color.black.opacity(0.88))
                    .overlay(Capsule().strokeBorder(Color.white.opacity(0.15), lineWidth: 0.7))
            )
            .shadow(color: .black.opacity(0.35), radius: 8, y: 3)
            .padding(.bottom, 6)
    }

    /// Grows cleanly DOWNWARD at the EXACT width of the MacBook notch (zero extra horizontal bulk!)
    private var notchDownwardDrop: some View {
        let topPad: CGFloat = viewModel.hasPhysicalNotch ? viewModel.notchHeight : 6
        let targetWidth: CGFloat = viewModel.hasPhysicalNotch ? max(180, viewModel.notchWidth) : 196
        let shape = UnevenRoundedRectangle(
            topLeadingRadius: 0,
            bottomLeadingRadius: 15,
            bottomTrailingRadius: 15,
            topTrailingRadius: 0,
            style: .continuous
        )

        return VStack(spacing: 0) {
            Color.clear.frame(height: topPad)
            notchLipContent
                .frame(width: targetWidth - 20, height: 24)
                .padding(.horizontal, 10)
                .padding(.top, 1)
                .padding(.bottom, 6)
        }
        .frame(width: targetWidth)
        .background(Color.black, in: shape)
        .overlay(
            shape.strokeBorder(
                LinearGradient(
                    colors: [Color.white.opacity(0.0), Color.white.opacity(0.14)],
                    startPoint: .top,
                    endPoint: .bottom
                ),
                lineWidth: 0.6
            )
        )
        .shadow(color: .black.opacity(0.45), radius: 10, y: 4)
        .padding(.horizontal, 10)
        .padding(.bottom, 10)
    }

    @ViewBuilder
    private var notchLipContent: some View {
        switch viewModel.state {
        case .recording(_, let duration, _):
            HStack(spacing: 8) {
                VoiceAnimationView(
                    style: viewModel.style,
                    level: viewModel.level,
                    bars: viewModel.bars,
                    isTranscribing: false,
                    isDemo: false
                )
                .frame(maxWidth: .infinity, maxHeight: 22)

                Text(formatDuration(duration))
                    .font(.system(size: 10.5, weight: .medium, design: .monospaced))
                    .foregroundStyle(.white.opacity(0.62))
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
                .frame(width: 72, height: 18)

                Text("Распознаю…")
                    .font(.system(size: 11, weight: .medium))
                    .foregroundStyle(.white.opacity(0.85))
            }

        case .pasted(let preview):
            HStack(spacing: 6) {
                Image(systemName: "checkmark.circle.fill")
                    .font(.system(size: 12))
                    .foregroundStyle(Color.green)
                Text(preview.isEmpty ? "Вставлено" : preview)
                    .font(.system(size: 11, weight: .medium))
                    .foregroundStyle(.white.opacity(0.92))
                    .lineLimit(1)
                    .truncationMode(.tail)
            }

        case .copied(let preview):
            HStack(spacing: 6) {
                Image(systemName: "doc.on.clipboard.fill")
                    .font(.system(size: 11))
                    .foregroundStyle(Color.blue)
                Text(preview.isEmpty ? "Скопировано" : preview)
                    .font(.system(size: 11, weight: .medium))
                    .foregroundStyle(.white.opacity(0.92))
                    .lineLimit(1)
                    .truncationMode(.tail)
            }

        case .cancelled:
            HStack(spacing: 5) {
                Image(systemName: "xmark.circle.fill")
                    .font(.system(size: 11))
                    .foregroundStyle(Color.secondary)
                Text("Отменено")
                    .font(.system(size: 11, weight: .medium))
                    .foregroundStyle(.white.opacity(0.75))
            }

        case .error(let message):
            HStack(spacing: 5) {
                Image(systemName: "exclamationmark.triangle.fill")
                    .font(.system(size: 11))
                    .foregroundStyle(Color.orange)
                Text(message)
                    .font(.system(size: 10.5, weight: .medium))
                    .foregroundStyle(.white)
                    .lineLimit(1)
                    .truncationMode(.tail)
            }

        case .hidden:
            EmptyView()
        }
    }

    /// Sleek compact floating capsule for "Сверху" and "Снизу"
    private var floatingCapsuleBar: some View {
        Group {
            switch viewModel.state {
            case .hidden:
                EmptyView()

            case .recording(_, let duration, _):
                HStack(spacing: 10) {
                    VoiceAnimationView(
                        style: viewModel.style,
                        level: viewModel.level,
                        bars: viewModel.bars,
                        isTranscribing: false,
                        isDemo: false
                    )
                    .frame(width: 116, height: 22)

                    Text(formatDuration(duration))
                        .font(.system(size: 11, weight: .medium, design: .monospaced))
                        .foregroundStyle(.white.opacity(0.70))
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
                    .frame(width: 68, height: 18)
                    Text("Распознаю…")
                        .font(.system(size: 11.5, weight: .medium))
                        .foregroundStyle(.white.opacity(0.9))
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
        .padding(.horizontal, 14)
        .padding(.vertical, 7)
        .background(
            Capsule()
                .fill(Color.black.opacity(0.92))
                .overlay(Capsule().strokeBorder(Color.white.opacity(0.14), lineWidth: 0.8))
                .shadow(color: .black.opacity(0.38), radius: 12, y: 5)
        )
        .padding(8)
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
            contentRect: NSRect(x: 0, y: 0, width: 220, height: 66),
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

    func setLiveText(_ text: String) {
        guard viewModel.position != .off else { return }
        if viewModel.liveText != text {
            viewModel.liveText = text
            repositionAndOrderFront()
        }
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
