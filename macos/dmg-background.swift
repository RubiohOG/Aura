// Draw both Finder resolutions in points. Finder supplies the draggable icons.
import AppKit

let output = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
let width = 660, height = 416
let bounds = NSRect(x: 0, y: 0, width: width, height: height)

func color(_ hex: Int, alpha: CGFloat = 1) -> NSColor {
    NSColor(srgbRed: CGFloat((hex >> 16) & 255) / 255,
            green: CGFloat((hex >> 8) & 255) / 255,
            blue: CGFloat(hex & 255) / 255, alpha: alpha)
}

func label(_ text: String, _ font: NSFont, _ ink: NSColor, y: CGFloat) {
    let attributes: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: ink]
    let string = text as NSString
    let size = string.size(withAttributes: attributes)
    string.draw(at: NSPoint(x: (bounds.width - size.width) / 2, y: y), withAttributes: attributes)
}

for scale in 1...2 {
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: width * scale, pixelsHigh: height * scale,
        bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
        colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    let context = NSGraphicsContext(bitmapImageRep: rep)!
    NSGraphicsContext.current = context
    context.cgContext.scaleBy(x: CGFloat(scale), y: CGFloat(scale))
    NSGradient(colors: [color(0x17142C), color(0x0C0D1C), color(0x181A37)])!
        .draw(in: bounds, angle: 26)
    for (x, y, hue) in [(86, 38, 0x7C41D8), (586, 328, 0x385BED)] {
        let center = NSPoint(x: x, y: y)
        NSGradient(colors: [color(hue, alpha: 0.39), color(hue, alpha: 0)])!
            .draw(fromCenter: center, radius: 0, toCenter: center, radius: 330, options: [])
    }
    for i in 0..<18 {
        let offset = CGFloat(i) * 2.4
        let wave = NSBezierPath()
        wave.move(to: NSPoint(x: -10, y: 15 + offset))
        wave.curve(to: NSPoint(x: 680, y: 80 - offset),
                   controlPoint1: NSPoint(x: 150, y: 158 + offset),
                   controlPoint2: NSPoint(x: 480, y: -131 + offset))
        color(0xC2ACFF, alpha: 0.15).setStroke()
        wave.lineWidth = 0.6
        wave.stroke()
    }
    label("Aura", .systemFont(ofSize: 41, weight: .bold), .white, y: 328)
    label("by Rubioh", .systemFont(ofSize: 13, weight: .medium), color(0xC7BFDE), y: 311)
    let arrow = NSBezierPath()
    arrow.move(to: NSPoint(x: 297, y: 210))
    arrow.line(to: NSPoint(x: 363, y: 210))
    arrow.move(to: NSPoint(x: 353, y: 220))
    arrow.line(to: NSPoint(x: 363, y: 210))
    arrow.line(to: NSPoint(x: 353, y: 200))
    arrow.lineWidth = 2.5
    arrow.lineCapStyle = .round
    arrow.lineJoinStyle = .round
    color(0xBEB6FA).setStroke()
    arrow.stroke()
    label("Drag Aura to Applications", .systemFont(ofSize: 17, weight: .medium), .white, y: 74)
    NSGraphicsContext.restoreGraphicsState()
    let name = scale == 1 ? "background.png" : "background@2x.png"
    try rep.representation(using: .png, properties: [:])!.write(to: output.appendingPathComponent(name))
}
