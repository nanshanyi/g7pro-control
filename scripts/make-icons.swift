import CoreGraphics
import ImageIO
import Foundation

let outDir = CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : "/tmp"
try? FileManager.default.createDirectory(atPath: outDir, withIntermediateDirectories: true)

func makeContext(_ w: Int, _ h: Int) -> CGContext {
    let cs = CGColorSpaceCreateDeviceRGB()
    return CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4,
                     space: cs, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
}

func savePNG(_ ctx: CGContext, _ path: String) {
    let img = ctx.makeImage()!
    let url = URL(fileURLWithPath: path) as CFURL
    let dest = CGImageDestinationCreateWithURL(url, "public.png" as CFString, 1, nil)!
    CGImageDestinationAddImage(dest, img, nil)
    CGImageDestinationFinalize(dest)
}

// --- App icon 1024 ---
let ctx = makeContext(1024, 1024)
let rect = CGRect(x: 64, y: 64, width: 896, height: 896)
ctx.addPath(CGPath(roundedRect: rect, cornerWidth: 200, cornerHeight: 200, transform: nil))
ctx.setFillColor(CGColor(red: 0.04, green: 0.48, blue: 0.96, alpha: 1))
ctx.fillPath()

ctx.setStrokeColor(CGColor(red: 1, green: 1, blue: 1, alpha: 1))
ctx.setLineWidth(46)
ctx.setLineCap(.round)
ctx.setLineJoin(.round)
ctx.addPath(CGPath(roundedRect: CGRect(x: 232, y: 396, width: 560, height: 330),
                   cornerWidth: 36, cornerHeight: 36, transform: nil))
ctx.strokePath()
ctx.move(to: CGPoint(x: 512, y: 396)); ctx.addLine(to: CGPoint(x: 512, y: 292)); ctx.strokePath()
ctx.move(to: CGPoint(x: 386, y: 286)); ctx.addLine(to: CGPoint(x: 638, y: 286)); ctx.strokePath()
savePNG(ctx, outDir + "/icon-1024.png")

// --- Tray template 32x32 (black glyph, alpha mask) ---
let t = makeContext(32, 32)
t.setStrokeColor(CGColor(red: 0, green: 0, blue: 0, alpha: 1))
t.setLineWidth(2.0)
t.setLineCap(.round)
t.setLineJoin(.round)
t.addPath(CGPath(roundedRect: CGRect(x: 3.5, y: 6.5, width: 25, height: 17),
                 cornerWidth: 2.5, cornerHeight: 2.5, transform: nil))
t.strokePath()
t.move(to: CGPoint(x: 16, y: 6.5)); t.addLine(to: CGPoint(x: 16, y: 3.4)); t.strokePath()
t.move(to: CGPoint(x: 10, y: 3.4)); t.addLine(to: CGPoint(x: 22, y: 3.4)); t.strokePath()
savePNG(t, outDir + "/tray-32.png")

let raw = Data(bytes: t.data!, count: 32 * 32 * 4)
try! raw.write(to: URL(fileURLWithPath: outDir + "/tray.rgba"))
print("icons written to \(outDir)")
