import SwiftUI

/// Native GPU-accelerated SwiftUI Canvas backdrop for all 6 PulsePlay Animated Live Themes
/// (`Cosmic Drift`, `Aurora Borealis`, `Cyber Rain`, `Sakura Breeze`, `Solar Ember`, `Abyssal Biolume`).
/// Pauses completely (0% CPU) on static themes, when live motion is disabled, or when backgrounded.
struct LiveThemeBackdrop: View {
    let theme: PulseThemeSpec
    let beatEnergy: Double
    let motionEnabled: Bool
    let dynamicAccent: Color?

    @Environment(\.scenePhase) private var scenePhase

    var body: some View {
        ZStack {
            theme.bgOuter.ignoresSafeArea()

            if theme.isLive {
                let paused = !motionEnabled || scenePhase != .active
                TimelineView(.animation(minimumInterval: 1.0 / 60.0, paused: paused)) { timeline in
                    let t = timeline.date.timeIntervalSinceReferenceDate
                    Canvas { ctx, size in
                        drawLiveScene(ctx: &ctx, size: size, t: t, themeId: theme.id, energy: beatEnergy)
                    }
                    .ignoresSafeArea()
                }
            } else {
                let bloom = dynamicAccent ?? theme.accent
                Canvas { ctx, size in
                    let center = CGPoint(x: size.width * 0.16, y: size.height * 0.10)
                    let radius = max(size.width, size.height) * (0.62 + beatEnergy * 0.14)
                    let grad = Gradient(colors: [bloom.opacity(min(0.30, 0.14 + beatEnergy * 0.10)), .clear])
                    ctx.fill(
                        Path(ellipseIn: CGRect(x: center.x - radius, y: center.y - radius, width: radius * 2, height: radius * 2)),
                        with: .radialGradient(grad, center: center, startRadius: 0, endRadius: radius)
                    )
                }
                .ignoresSafeArea()
            }
        }
    }

    private func hash01(_ seed: Int) -> Double {
        var x = UInt64(bitPattern: Int64(seed &* 747796405 &+ 2891336453))
        x = ((x >> ((x >> 28) + 4)) ^ x) &* 277803737
        x = (x >> 22) ^ x
        return Double(x & 0xFFFF) / 65535.0
    }

    private func drawLiveScene(ctx: inout GraphicsContext, size: CGSize, t: Double, themeId: String, energy: Double) {
        switch themeId {
        case "cosmic-drift":
            drawCosmic(ctx: &ctx, size: size, t: t, energy: energy)
        case "aurora-borealis":
            drawAurora(ctx: &ctx, size: size, t: t, energy: energy)
        case "cyber-rain":
            drawCyberRain(ctx: &ctx, size: size, t: t, energy: energy)
        case "sakura-breeze":
            drawSakura(ctx: &ctx, size: size, t: t, energy: energy)
        case "solar-ember":
            drawSolarEmber(ctx: &ctx, size: size, t: t, energy: energy)
        case "abyssal-biolume":
            drawAbyssal(ctx: &ctx, size: size, t: t, energy: energy)
        default:
            break
        }
    }

    // 1. Cosmic Drift: Nebula blooms + parallax drifting twinkling stars + shooting meteors + tumbling rocky asteroids
    private func drawCosmic(ctx: inout GraphicsContext, size: CGSize, t: Double, energy: Double) {
        let boost = 1.0 + energy * 0.65
        let neb1 = CGPoint(x: size.width * 0.82, y: size.height * 0.16)
        let r1 = max(size.width, size.height) * 0.55
        ctx.fill(
            Path(ellipseIn: CGRect(x: neb1.x - r1, y: neb1.y - r1, width: r1 * 2, height: r1 * 2)),
            with: .radialGradient(Gradient(colors: [Color(hex: 0x8B7DFF, alpha: 0.15 + energy * 0.08), .clear]), center: neb1, startRadius: 0, endRadius: r1)
        )
        let neb2 = CGPoint(x: size.width * 0.14, y: size.height * 0.78)
        let r2 = max(size.width, size.height) * 0.46
        ctx.fill(
            Path(ellipseIn: CGRect(x: neb2.x - r2, y: neb2.y - r2, width: r2 * 2, height: r2 * 2)),
            with: .radialGradient(Gradient(colors: [Color(hex: 0x38E8FF, alpha: 0.10 + energy * 0.06), .clear]), center: neb2, startRadius: 0, endRadius: r2)
        )

        // Parallax drifting stars
        let tints = [Color.white, Color(hex: 0xCFE0FF), Color(hex: 0xD9CCFF), Color(hex: 0xA8F0FF)]
        for i in 0..<130 {
            let speed = 0.006 + hash01(i * 3 + 1) * 0.020
            let rawY = (hash01(i * 3 + 2) + t * speed * boost).truncatingRemainder(dividingBy: 1.0)
            let rawX = (hash01(i * 3 + 3) - t * speed * 0.25 * boost).truncatingRemainder(dividingBy: 1.0)
            let x = (rawX < 0 ? rawX + 1.0 : rawX) * size.width
            let y = rawY * size.height
            let rad = 0.9 + hash01(i * 5) * 1.8
            let tw = 0.42 + 0.58 * (0.5 + 0.5 * sin(t * 2.4 + Double(i)))
            let c = tints[i % tints.count].opacity(tw * 0.85)
            ctx.fill(Path(ellipseIn: CGRect(x: x - rad, y: y - rad, width: rad * 2, height: rad * 2)), with: .color(c))
        }

        // Shooting meteors
        for m in 0..<2 {
            let cycle = 4.5 + Double(m) * 2.3
            let local = (t + Double(m) * 1.9).truncatingRemainder(dividingBy: cycle)
            if local < 0.85 {
                let prog = local / 0.85
                let sx = (0.35 + hash01(m * 19 + Int(t / cycle)) * 0.65) * size.width
                let sy = (0.04 + hash01(m * 31 + Int(t / cycle)) * 0.28) * size.height
                let head = CGPoint(x: sx - prog * size.width * 0.45, y: sy + prog * size.height * 0.24)
                let tail = CGPoint(x: head.x + 85, y: head.y - 45)
                var path = Path()
                path.move(to: head)
                path.addLine(to: tail)
                ctx.stroke(
                    path,
                    with: .linearGradient(Gradient(colors: [.white.opacity((1.0 - prog) * 0.9), .clear]), startPoint: head, endPoint: tail),
                    style: StrokeStyle(lineWidth: 2.2, lineCap: .round)
                )
            }
        }

        // Tumbling faceted rocky asteroids with glowing trails
        for a in 0..<5 {
            let period = 16.0 + Double(a) * 4.2
            let prog = ((t * (0.85 + energy * 0.35)) + Double(a) * 3.7).truncatingRemainder(dividingBy: period) / period
            let startX = (-0.10 + hash01(a * 11) * 0.75) * size.width
            let cx = startX + prog * size.width * 0.85
            let cy = (-0.08 + prog * 1.18) * size.height
            let rad = 8.0 + hash01(a * 13) * 10.0
            let trailColor = a % 3 == 0 ? Color(hex: 0x4CD8FF) : Color(hex: 0xFF8844)
            let tail = CGPoint(x: cx - 64, y: cy - 86)
            var trail = Path()
            trail.move(to: CGPoint(x: cx, y: cy))
            trail.addLine(to: tail)
            ctx.stroke(
                trail,
                with: .linearGradient(Gradient(colors: [trailColor.opacity(0.42 + energy * 0.2), .clear]), startPoint: CGPoint(x: cx, y: cy), endPoint: tail),
                style: StrokeStyle(lineWidth: rad * 0.78, lineCap: .round)
            )

            let angle = t * (a % 2 == 0 ? 1.1 : -0.9) + Double(a)
            var rock = Path()
            for v in 0..<7 {
                let theta = angle + (Double(v) / 7.0) * 2.0 * Double.pi
                let rScale = 0.72 + hash01(a * 23 + v) * 0.38
                let pt = CGPoint(x: cx + cos(theta) * rad * rScale, y: cy + sin(theta) * rad * rScale)
                if v == 0 { rock.move(to: pt) } else { rock.addLine(to: pt) }
            }
            rock.closeSubpath()
            ctx.fill(
                rock,
                with: .linearGradient(
                    Gradient(colors: [Color(hex: 0x7884A8), Color(hex: 0x333B56), Color(hex: 0x141828)]),
                    startPoint: CGPoint(x: cx - rad, y: cy - rad),
                    endPoint: CGPoint(x: cx + rad, y: cy + rad)
                )
            )
        }
    }

    // 2. Aurora Borealis: Arctic stars + 3 additive flowing sinusoidal curtains + rising ice motes
    private func drawAurora(ctx: inout GraphicsContext, size: CGSize, t: Double, energy: Double) {
        for i in 0..<85 {
            let x = hash01(i * 7 + 1) * size.width
            let y = hash01(i * 7 + 2) * size.height * 0.65
            let tw = 0.35 + 0.65 * (0.5 + 0.5 * sin(t * 1.7 + Double(i)))
            let r = 0.8 + hash01(i * 7 + 3) * 1.4
            ctx.fill(Path(ellipseIn: CGRect(x: x, y: y, width: r * 2, height: r * 2)), with: .color(Color(hex: 0xE0FFF8, alpha: tw * 0.72)))
        }

        let ribbons: [(Double, Color, Double)] = [
            (0.24, Color(hex: 0x2EF2B8), 0.24),
            (0.36, Color(hex: 0x24D8FF), 0.19),
            (0.47, Color(hex: 0xA855F7), 0.17)
        ]
        let boost = 1.0 + energy * 0.55
        ctx.blendMode = .plusLighter
        for (idx, item) in ribbons.enumerated() {
            let yBase = size.height * item.0
            let h = size.height * 0.22 * boost
            var path = Path()
            let steps = 20
            for s in 0...steps {
                let f = Double(s) / Double(steps)
                let x = f * size.width
                let wave = sin(f * 5.2 + t * (0.55 + Double(idx) * 0.18) + Double(idx) * 1.7) * 42 + cos(f * 2.8 - t * 0.38) * 26
                let pt = CGPoint(x: x, y: yBase + wave)
                if s == 0 { path.move(to: pt) } else { path.addLine(to: pt) }
            }
            for s in stride(from: steps, through: 0, by: -1) {
                let f = Double(s) / Double(steps)
                let x = f * size.width
                let wave = sin(f * 5.2 + t * (0.55 + Double(idx) * 0.18) + Double(idx) * 1.7) * 42
                path.addLine(to: CGPoint(x: x, y: yBase + wave + h))
            }
            path.closeSubpath()
            ctx.fill(
                path,
                with: .linearGradient(
                    Gradient(colors: [.clear, item.1.opacity(min(0.45, item.2 * boost)), .clear]),
                    startPoint: CGPoint(x: 0, y: yBase - 50),
                    endPoint: CGPoint(x: 0, y: yBase + h + 50)
                )
            )
        }
        ctx.blendMode = .normal

        for i in 0..<36 {
            let yFrac = 1.0 - (hash01(i * 9 + 1) + t * (0.03 + hash01(i * 9 + 2) * 0.05)).truncatingRemainder(dividingBy: 1.0)
            let x = (hash01(i * 9 + 3) + sin(t + Double(i)) * 0.02) * size.width
            let r = 1.5 + hash01(i * 9 + 4) * 2.4
            ctx.fill(Path(ellipseIn: CGRect(x: x, y: yFrac * size.height, width: r * 2, height: r * 2)), with: .color(Color(hex: 0x72F6DA, alpha: 0.52)))
        }
    }

    // 3. Cyber Rain: Neon bokeh orbs + bass flash + angled cyan/magenta rain streaks
    private func drawCyberRain(ctx: inout GraphicsContext, size: CGSize, t: Double, energy: Double) {
        let colors = [Color(hex: 0x00E5FF), Color(hex: 0xFF2A85), Color(hex: 0x8B5CF6)]
        for i in 0..<14 {
            let cx = (hash01(i * 5 + 1) + sin(t * 0.25 + Double(i)) * 0.06) * size.width
            let cy = (hash01(i * 5 + 2) + cos(t * 0.22 + Double(i)) * 0.06) * size.height
            let rad = 44.0 + hash01(i * 5 + 3) * 82.0
            let col = colors[i % colors.count]
            ctx.fill(
                Path(ellipseIn: CGRect(x: cx - rad, y: cy - rad, width: rad * 2, height: rad * 2)),
                with: .radialGradient(Gradient(colors: [col.opacity(0.14), .clear]), center: CGPoint(x: cx, y: cy), startRadius: 0, endRadius: rad)
            )
        }

        if energy > 0.65 {
            ctx.fill(Path(CGRect(origin: .zero, size: size)), with: .color(Color(hex: 0x00E5FF, alpha: (energy - 0.65) * 0.28)))
        }

        let boost = 1.0 + energy * 0.45
        for i in 0..<95 {
            let speed = 0.55 + hash01(i * 3 + 1) * 0.65
            let yFrac = (hash01(i * 3 + 2) + t * speed * boost).truncatingRemainder(dividingBy: 1.0)
            let xFrac = (hash01(i * 3 + 3) - t * speed * 0.14 * boost).truncatingRemainder(dividingBy: 1.0)
            let sx = (xFrac < 0 ? xFrac + 1.0 : xFrac) * size.width
            let sy = yFrac * size.height
            let len = 26.0 + hash01(i * 3 + 4) * 48.0
            let end = CGPoint(x: sx - len * 0.15, y: sy + len)
            var p = Path()
            p.move(to: CGPoint(x: sx, y: sy))
            p.addLine(to: end)
            let col = i % 3 == 0 ? Color(hex: 0xFF2A85) : Color(hex: 0x00E5FF)
            ctx.stroke(
                p,
                with: .linearGradient(Gradient(colors: [.clear, col.opacity(0.46)]), startPoint: CGPoint(x: sx, y: sy), endPoint: end),
                style: StrokeStyle(lineWidth: 1.5, lineCap: .round)
            )
        }
    }

    // 4. Sakura Breeze: Night stars + moon halo + tumbling cherry-blossom petals + golden fireflies
    private func drawSakura(ctx: inout GraphicsContext, size: CGSize, t: Double, energy: Double) {
        let moonCenter = CGPoint(x: size.width * 0.84, y: size.height * 0.14)
        let haloR = size.width * 0.44
        ctx.fill(
            Path(ellipseIn: CGRect(x: moonCenter.x - haloR, y: moonCenter.y - haloR, width: haloR * 2, height: haloR * 2)),
            with: .radialGradient(Gradient(colors: [Color(hex: 0xFFD6E8, alpha: 0.24), .clear]), center: moonCenter, startRadius: 0, endRadius: haloR)
        )
        ctx.fill(Path(ellipseIn: CGRect(x: moonCenter.x - 20, y: moonCenter.y - 20, width: 40, height: 40)), with: .color(Color(hex: 0xFFF0F6, alpha: 0.78)))

        let tints = [Color(hex: 0xFFB7D5), Color(hex: 0xFF8FB8), Color(hex: 0xFFD6E8), Color(hex: 0xFFE5F0)]
        let boost = 1.0 + energy * 0.40
        for i in 0..<40 {
            let speed = 0.04 + hash01(i * 5 + 1) * 0.045
            let yFrac = (hash01(i * 5 + 2) + t * speed * boost).truncatingRemainder(dividingBy: 1.0)
            let sway = sin(t * 1.3 + Double(i)) * 0.05
            let xFrac = (hash01(i * 5 + 3) + t * 0.02 + sway).truncatingRemainder(dividingBy: 1.0)
            let cx = (xFrac < 0 ? xFrac + 1.0 : xFrac) * size.width
            let cy = yFrac * size.height
            let s = 6.5 + hash01(i * 5 + 4) * 7.5
            let flip = 0.35 + 0.65 * abs(cos(t * 1.8 + Double(i)))

            var copy = ctx
            copy.translateBy(x: cx, y: cy)
            copy.rotate(by: .radians(t * (i % 2 == 0 ? 1.2 : -1.0) + Double(i)))
            copy.scaleBy(x: 1.0, y: flip)
            var petal = Path()
            petal.move(to: CGPoint(x: 0, y: -s))
            petal.addCurve(to: CGPoint(x: 0, y: s), control1: CGPoint(x: s * 0.9, y: -s * 0.4), control2: CGPoint(x: s * 0.7, y: s * 0.8))
            petal.addCurve(to: CGPoint(x: 0, y: -s), control1: CGPoint(x: -s * 0.7, y: s * 0.8), control2: CGPoint(x: -s * 0.9, y: -s * 0.4))
            copy.fill(petal, with: .color(tints[i % tints.count].opacity(0.68)))
        }

        for i in 0..<22 {
            let yFrac = 1.0 - (hash01(i * 7 + 1) + t * 0.028).truncatingRemainder(dividingBy: 1.0)
            let x = (hash01(i * 7 + 2) + sin(t * 1.4 + Double(i)) * 0.03) * size.width
            let glow = 0.4 + 0.6 * (0.5 + 0.5 * sin(t * 2.5 + Double(i)))
            ctx.fill(Path(ellipseIn: CGRect(x: x, y: yFrac * size.height, width: 4.4, height: 4.4)), with: .color(Color(hex: 0xFFD6A5, alpha: glow * 0.78)))
        }
    }

    // 5. Solar Ember: Beat-reactive furnace heat glow + rising flickering fire embers
    private func drawSolarEmber(ctx: inout GraphicsContext, size: CGSize, t: Double, energy: Double) {
        let furnace = min(0.45, 0.22 + energy * 0.18)
        ctx.fill(
            Path(CGRect(origin: .zero, size: size)),
            with: .linearGradient(
                Gradient(colors: [.clear, Color(hex: 0xFF4500, alpha: furnace * 0.5), Color(hex: 0xFF6A2B, alpha: furnace)]),
                startPoint: CGPoint(x: 0, y: size.height * 0.45),
                endPoint: CGPoint(x: 0, y: size.height)
            )
        )
        let colors = [Color(hex: 0xFF6A2B), Color(hex: 0xFFC247), Color(hex: 0xFF9248)]
        let boost = 1.0 + energy * 0.85
        for i in 0..<72 {
            let speed = 0.035 + hash01(i * 5 + 1) * 0.09
            let yFrac = 1.0 - (hash01(i * 5 + 2) + t * speed * boost).truncatingRemainder(dividingBy: 1.0)
            let x = (hash01(i * 5 + 3) + sin(t * 2.0 + Double(i)) * 0.025) * size.width
            let y = yFrac * size.height
            let r = 1.6 + hash01(i * 5 + 4) * 3.0
            let flick = 0.5 + 0.5 * (0.5 + 0.5 * sin(t * 6.0 + Double(i)))
            let c = colors[i % colors.count]
            ctx.fill(Path(ellipseIn: CGRect(x: x - r * 3, y: y - r * 3, width: r * 6, height: r * 6)), with: .color(c.opacity(flick * 0.22)))
            ctx.fill(Path(ellipseIn: CGRect(x: x - r, y: y - r, width: r * 2, height: r * 2)), with: .color(c.opacity(flick * 0.90)))
        }
    }

    // 6. Abyssal Biolume: Underwater light shafts + pulsing bioluminescent jellyfish + plankton
    private func drawAbyssal(ctx: inout GraphicsContext, size: CGSize, t: Double, energy: Double) {
        ctx.blendMode = .plusLighter
        for i in 0..<5 {
            let sway = sin(t * 0.45 + Double(i) * 1.1) * 42
            let topX = size.width * (0.12 + Double(i) * 0.20) + sway
            var shaft = Path()
            shaft.move(to: CGPoint(x: topX - 22, y: 0))
            shaft.addLine(to: CGPoint(x: topX + 22, y: 0))
            shaft.addLine(to: CGPoint(x: topX + 100, y: size.height * 0.78))
            shaft.addLine(to: CGPoint(x: topX - 60, y: size.height * 0.78))
            shaft.closeSubpath()
            ctx.fill(
                shaft,
                with: .linearGradient(
                    Gradient(colors: [Color(hex: 0x24D8FF, alpha: 0.08 + energy * 0.04), .clear]),
                    startPoint: .zero,
                    endPoint: CGPoint(x: 0, y: size.height * 0.78)
                )
            )
        }
        ctx.blendMode = .normal

        for j in 0..<6 {
            let speed = 0.018 + hash01(j * 7 + 1) * 0.018
            let yFrac = 1.12 - (hash01(j * 7 + 2) + t * speed * (1.0 + energy * 0.45)).truncatingRemainder(dividingBy: 1.24)
            let cx = (0.12 + hash01(j * 7 + 3) * 0.76 + sin(t * 0.7 + Double(j)) * 0.025) * size.width
            let cy = yFrac * size.height
            let rad = 20.0 + hash01(j * 7 + 4) * 16.0
            let pulse = sin(t * 2.2 + Double(j))
            let rx = rad * (1.0 + pulse * 0.12)
            let ry = rad * 0.65 * (1.0 - pulse * 0.08)
            let col = j % 2 == 0 ? Color(hex: 0x24D8FF) : Color(hex: 0x9C7BFF)

            ctx.fill(
                Path(ellipseIn: CGRect(x: cx - rx * 2, y: cy - rx * 2, width: rx * 4, height: rx * 4)),
                with: .radialGradient(Gradient(colors: [col.opacity(0.18 + energy * 0.1), .clear]), center: CGPoint(x: cx, y: cy), startRadius: 0, endRadius: rx * 2)
            )

            var bell = Path()
            bell.addArc(center: CGPoint(x: cx, y: cy), radius: rx, startAngle: .degrees(180), endAngle: .degrees(0), clockwise: false)
            bell.closeSubpath()
            ctx.fill(bell, with: .color(col.opacity(0.42)))

            for tent in -2...2 {
                let sx = cx + Double(tent) * (rx * 0.34)
                let wave = sin(t * 2.8 + Double(j) + Double(tent) * 0.8) * 10
                var tp = Path()
                tp.move(to: CGPoint(x: sx, y: cy))
                tp.addQuadCurve(to: CGPoint(x: sx - wave * 0.7, y: cy + ry * 3.1), control: CGPoint(x: sx + wave, y: cy + ry * 1.6))
                ctx.stroke(tp, with: .color(col.opacity(0.32)), style: StrokeStyle(lineWidth: 1.5, lineCap: .round))
            }
        }

        for i in 0..<60 {
            let yFrac = 1.0 - (hash01(i * 11 + 1) + t * 0.025).truncatingRemainder(dividingBy: 1.0)
            let x = hash01(i * 11 + 2) * size.width
            let glow = 0.4 + 0.6 * (0.5 + 0.5 * sin(t * 2.1 + Double(i)))
            ctx.fill(Path(ellipseIn: CGRect(x: x, y: yFrac * size.height, width: 3.2, height: 3.2)), with: .color(Color(hex: 0x7CE8FF, alpha: glow * 0.65)))
        }
    }
}
