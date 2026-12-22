// Draw the sidebar's music note directly at every macOS icon resolution.
// Usage: swift rubioh-icon.swift /path/to/ytm-rs.iconset
import AppKit

let destination = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
for points in [16, 32, 128, 256, 512] {
    for scale in [1, 2] {
        let pixels = points * scale
        let image = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: pixels, pixelsHigh: pixels,
            bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
            colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
        let graphics = NSGraphicsContext(bitmapImageRep: image)!
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current = graphics
        let ctx = graphics.cgContext
        let factor = CGFloat(pixels) / 1024
        ctx.scaleBy(x: factor, y: factor)
        let bounds = NSRect(x: 96, y: 96, width: 832, height: 832)
        let plate = NSBezierPath(roundedRect: bounds, xRadius: 196, yRadius: 196)
        ctx.saveGState()
        ctx.setShadow(offset: CGSize(width: 0, height: -12), blur: 20,
                      color: NSColor.black.withAlphaComponent(0.26).cgColor)
        NSColor.systemRed.setFill()
        plate.fill()
        ctx.restoreGState()
        plate.addClip()
        let upper = NSColor(srgbRed: 1.0, green: 0.30, blue: 0.29, alpha: 1)
        let lower = NSColor(srgbRed: 0.76, green: 0.025, blue: 0.18, alpha: 1)
        NSGradient(starting: lower, ending: upper)!.draw(in: bounds, angle: 78)
        NSColor.white.withAlphaComponent(0.33).setStroke()
        plate.lineWidth = 12
        plate.stroke()
        NSColor.white.setFill()
        NSColor.white.setStroke()
        ctx.setShadow(offset: CGSize(width: 0, height: -5), blur: 8,
                      color: NSColor.black.withAlphaComponent(0.12).cgColor)
        let stem = NSBezierPath()
        stem.move(to: NSPoint(x: 404, y: 331))
        stem.line(to: NSPoint(x: 404, y: 650))
        stem.line(to: NSPoint(x: 714, y: 725))
        stem.line(to: NSPoint(x: 714, y: 409))
        stem.lineCapStyle = .round
        stem.lineJoinStyle = .round
        stem.lineWidth = 50
        stem.stroke()
        let beam = NSBezierPath()
        beam.move(to: NSPoint(x: 406, y: 618))
        beam.line(to: NSPoint(x: 710, y: 692))
        beam.lineWidth = 72
        beam.stroke()
        for (x, y) in [(336.0, 332.0), (646.0, 410.0)] {
            ctx.saveGState()
            ctx.translateBy(x: x, y: y)
            ctx.rotate(by: 0.27)
            NSBezierPath(ovalIn: NSRect(x: -92, y: -70, width: 184, height: 140)).fill()
            ctx.restoreGState()
        }
        NSGraphicsContext.restoreGraphicsState()
        let suffix = scale == 1 ? "" : "@2x"
        let name = "icon_\(points)x\(points)\(suffix).png"
        try image.representation(using: .png, properties: [:])!.write(to: destination.appendingPathComponent(name))
    }
}
