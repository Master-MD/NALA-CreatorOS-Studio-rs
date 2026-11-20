import Cocoa

let args = CommandLine.arguments
let outPath = args.count > 1 ? args[1] : "assets/icon_1024.png"
let size = 1024

let rep = NSBitmapImageRep(
    bitmapDataPlanes: nil,
    pixelsWide: size,
    pixelsHigh: size,
    bitsPerSample: 8,
    samplesPerPixel: 4,
    hasAlpha: true,
    isPlanar: false,
    colorSpaceName: .deviceRGB,
    bytesPerRow: 0,
    bitsPerPixel: 0
)!

NSGraphicsContext.saveGraphicsState()
NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)

let rect = NSRect(x: 0, y: 0, width: size, height: size)
let bgPath = NSBezierPath(roundedRect: rect.insetBy(dx: 48, dy: 48), xRadius: 210, yRadius: 210)
let grad = NSGradient(colors: [
    NSColor(calibratedRed: 0.04, green: 0.06, blue: 0.09, alpha: 1.0),
    NSColor(calibratedRed: 0.06, green: 0.16, blue: 0.14, alpha: 1.0),
    NSColor(calibratedRed: 0.03, green: 0.04, blue: 0.06, alpha: 1.0)
])!
grad.draw(in: bgPath, angle: -45)

NSColor(calibratedRed: 0.06, green: 0.72, blue: 0.50, alpha: 0.85).setStroke()
bgPath.lineWidth = 18
bgPath.stroke()

// Precision cinema lens aperture ring
let ringRect = NSRect(x: 212, y: 212, width: 600, height: 600)
let ring = NSBezierPath(ovalIn: ringRect)
NSColor(calibratedRed: 0.06, green: 0.72, blue: 0.50, alpha: 0.25).setFill()
ring.fill()
NSColor(calibratedRed: 0.06, green: 0.72, blue: 0.50, alpha: 0.95).setStroke()
ring.lineWidth = 22
ring.stroke()

// Inner amber cinema frame dot
let inner = NSBezierPath(ovalIn: NSRect(x: 342, y: 342, width: 340, height: 340))
NSColor(calibratedRed: 0.04, green: 0.06, blue: 0.09, alpha: 0.96).setFill()
inner.fill()
NSColor(calibratedRed: 0.96, green: 0.62, blue: 0.05, alpha: 0.92).setStroke()
inner.lineWidth = 14
inner.stroke()

let attrs: [NSAttributedString.Key: Any] = [
    .font: NSFont.monospacedSystemFont(ofSize: 168, weight: .bold),
    .foregroundColor: NSColor(calibratedRed: 0.93, green: 0.97, blue: 0.95, alpha: 1.0)
]
let title = NSAttributedString(string: "RS", attributes: attrs)
let ts = title.size()
title.draw(at: NSPoint(x: (CGFloat(size) - ts.width) / 2.0, y: (CGFloat(size) - ts.height) / 2.0))

NSGraphicsContext.restoreGraphicsState()

let pngData = rep.representation(using: .png, properties: [:])!
try FileManager.default.createDirectory(at: URL(fileURLWithPath: outPath).deletingLastPathComponent(), withIntermediateDirectories: true)
try pngData.write(to: URL(fileURLWithPath: outPath))
print("Generated icon: \(outPath)")
