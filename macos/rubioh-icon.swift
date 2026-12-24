// Render the shared Onda artwork for the Dock. Pass --sidebar to refresh
// the unpadded PNG embedded by Rust after editing assets/icon/onda.svg.
import AppKit

let assets = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
    .appendingPathComponent("../assets/icon")
let artwork = NSImage(contentsOf: assets.appendingPathComponent("onda.svg"))!
artwork.cacheMode = .never

func render(_ pixels: Int, padded: Bool) throws -> Data {
    let image = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: pixels, pixelsHigh: pixels,
        bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
        colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    let graphics = NSGraphicsContext(bitmapImageRep: image)!
    NSGraphicsContext.saveGraphicsState()
    defer { NSGraphicsContext.restoreGraphicsState() }
    NSGraphicsContext.current = graphics
    graphics.imageInterpolation = .high
    let size = CGFloat(pixels)
    let padding = padded ? (size * 96 / 1024).rounded() : 0
    let rect = NSRect(x: 0, y: 0, width: size, height: size).insetBy(dx: padding, dy: padding)
    if padded && pixels >= 64 {
        graphics.cgContext.setShadow(offset: CGSize(width: 0, height: -size * 0.012), blur: size * 0.02,
                                    color: NSColor.black.withAlphaComponent(0.26).cgColor)
    }
    artwork.draw(in: rect)
    return image.representation(using: .png, properties: [:])!
}

if CommandLine.arguments[1] == "--sidebar" {
    try render(256, padded: false).write(to: assets.appendingPathComponent("onda.png"))
} else {
    let destination = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
    for points in [16, 32, 128, 256, 512] {
        for scale in [1, 2] {
            let suffix = scale == 1 ? "" : "@2x"
            let name = "icon_\(points)x\(points)\(suffix).png"
            try render(points * scale, padded: true).write(to: destination.appendingPathComponent(name))
        }
    }
}
