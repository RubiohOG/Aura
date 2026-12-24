// Deterministic test fixtures. Each palette has distinct shadow and highlight hues.
// Use identical dimensions and encoding for every sample. The benchmark keeps
// using the same fixtures as phase 0 so that its measurements remain comparable.
import AppKit

let directory = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
let palettes = [
    [0x0B0730, 0x4335CF, 0x4AACFA, 0xF5A7EC],
    [0x320C28, 0x9E193B, 0xFE5235, 0xFFC768],
    [0x120E14, 0x603048, 0xF07F93, 0xFFE7CE],
    [0x011D22, 0x006076, 0x3CC6AE, 0xD6FCBB],
    [0x06102B, 0x103DB1, 0x079BEB, 0xCAF2FE],
    [0x441A0C, 0xCC591A, 0xFCA43B, 0xFFFBAE],
    [0x270B34, 0x58299D, 0xF06EB8, 0xFFE6FA],
    [0x0D0C0D, 0x555253, 0xACADAC, 0xFFFFFF],
]

let large = CommandLine.arguments.dropFirst(2).first == "--large"
let size = large ? 1024 : 512
func sample(_ palette: [Int], _ t: Double, _ channel: Int) -> Double {
    let v = min(3, max(0, t * 3))
    let i = min(2, Int(v))
    let shift = 16 - 8 * channel
    let a = Double(palette[i] >> shift & 255)
    let b = Double(palette[i+1] >> shift & 255)
    return a + (v - Double(i)) * (b - a)
}

for (k, name) in CommandLine.arguments.dropFirst(large ? 3 : 2).enumerated() {
    let palette = palettes[k % palettes.count]
    let phase = Double(k) * 1.4
    let image = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: size, pixelsHigh: size,
        bitsPerSample: 8, samplesPerPixel: 3, hasAlpha: false, isPlanar: false,
        colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    let buffer = image.bitmapData!
    var seed = UInt32(k + 1121)
    for row in 0..<size {
        for col in 0..<size {
            let x = Double(col) / Double(size)
            let y = Double(row) / Double(size)
            let r = hypot(x - 0.53 - 0.22 * sin(phase), y - 0.42 - 0.12 * sin(phase))
            var v = 0.03 + 0.54 * y + 0.55 * exp(-4.2 * r)
            if r < 0.146 { v = 1.18 - y * 0.61 }
            for n in 0..<6 {
                let d = Double(n)
                let z = x * (5.0 + 1.2 * cos(phase)) + phase + d * 1.34
                let h = 0.54 + d * 0.069 + 0.081 * sin(z) + 0.026 * sin(z * 2.34)
                if y > h {
                    v = 0.46 - d * 0.081 - 0.58 * (y - h) + 0.18 * exp(-42 * (y - h))
                }
            }
            seed = 1664525 &* seed &+ 1013904223
            let noise = (Double(seed) / Double(UInt32.max) - 0.5) * 18
            for channel in 0..<3 {
                let value = Int(sample(palette, v, channel) + noise)
                buffer[row * image.bytesPerRow + col * 3 + channel] = UInt8(clamping: value)
            }
        }
    }
    let bytes = image.representation(using: .jpeg, properties: [.compressionFactor: 0.94])!
    try bytes.write(to: directory.appendingPathComponent(name + ".jpg"))
}
