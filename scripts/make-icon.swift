#!/usr/bin/env swift
import AppKit

guard CommandLine.arguments.count >= 2 else {
    fputs("Usage: make-icon.swift <output_iconset_dir>\n", stderr)
    exit(1)
}

let outDir = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
try FileManager.default.createDirectory(at: outDir, withIntermediateDirectories: true)

func renderIcon(px: Int) -> Data? {
    let size = CGSize(width: px, height: px)
    let rep = NSBitmapImageRep(
        bitmapDataPlanes: nil,
        pixelsWide: px,
        pixelsHigh: px,
        bitsPerSample: 8,
        samplesPerPixel: 4,
        hasAlpha: true,
        isPlanar: false,
        colorSpaceName: .deviceRGB,
        bytesPerRow: 0,
        bitsPerPixel: 0
    )!
    rep.size = size

    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)

    let rect = CGRect(origin: .zero, size: size)
    let inset = rect.width * 0.08
    let cardRect = rect.insetBy(dx: inset, dy: inset)
    let radius = cardRect.width * 0.225
    let path = NSBezierPath(roundedRect: cardRect, xRadius: radius, yRadius: radius)

    let gradient = NSGradient(colors: [
        NSColor(calibratedRed: 0.16, green: 0.45, blue: 0.98, alpha: 1.0),
        NSColor(calibratedRed: 0.27, green: 0.24, blue: 0.85, alpha: 1.0)
    ])!
    gradient.draw(in: path, angle: -55)

    // Subtle border highlight
    NSColor.white.withAlphaComponent(0.22).setStroke()
    path.lineWidth = max(1, CGFloat(px) * 0.012)
    path.stroke()

    // Soundwave bars in the center
    let barHeights: [CGFloat] = [0.22, 0.42, 0.62, 0.48, 0.30]
    let barCount = barHeights.count
    let barWidth = cardRect.width * 0.085
    let spacing = cardRect.width * 0.065
    let totalW = CGFloat(barCount) * barWidth + CGFloat(barCount - 1) * spacing
    let startX = cardRect.midX - totalW / 2

    NSColor.white.withAlphaComponent(0.96).setFill()
    for (i, hRatio) in barHeights.enumerated() {
        let h = cardRect.height * hRatio
        let x = startX + CGFloat(i) * (barWidth + spacing)
        let y = cardRect.midY - h / 2
        let barRect = CGRect(x: x, y: y, width: barWidth, height: h)
        NSBezierPath(roundedRect: barRect, xRadius: barWidth / 2, yRadius: barWidth / 2).fill()
    }

    NSGraphicsContext.restoreGraphicsState()
    return rep.representation(using: .png, properties: [:])
}

let specs: [(String, Int)] = [
    ("icon_16x16.png", 16),
    ("icon_16x16@2x.png", 32),
    ("icon_32x32.png", 32),
    ("icon_32x32@2x.png", 64),
    ("icon_128x128.png", 128),
    ("icon_128x128@2x.png", 256),
    ("icon_256x256.png", 256),
    ("icon_256x256@2x.png", 512),
    ("icon_512x512.png", 512),
    ("icon_512x512@2x.png", 1024)
]

for (name, px) in specs {
    if let data = renderIcon(px: px) {
        try data.write(to: outDir.appendingPathComponent(name))
    }
}
