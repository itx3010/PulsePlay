package com.pulseplay.android.ui.theme

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin
import kotlin.random.Random

/**
 * High-craft 60fps native Compose Canvas engine rendering all 6 PulsePlay Animated Live Themes:
 * Cosmic Drift, Aurora Borealis, Cyber Rain, Sakura Breeze, Solar Ember, and Abyssal Biolume.
 * Runs 0% CPU when a static theme is active, when motion is paused, or when app is backgrounded.
 */
@Composable
fun LiveThemeBackdrop(
    theme: PulseThemeSpec,
    beatEnergy: Float,
    motionEnabled: Boolean,
    dynamicAccent: Color?,
    modifier: Modifier = Modifier
) {
    val lifecycleOwner = LocalLifecycleOwner.current
    var frameTick by remember { mutableLongStateOf(0L) }
    val engine = remember(theme.id) { LiveSceneState(theme.id) }

    val shouldAnimate = theme.isLive && motionEnabled

    LaunchedEffect(theme.id, shouldAnimate) {
        if (!shouldAnimate) return@LaunchedEffect
        var lastNs = 0L
        while (true) {
            withFrameNanos { frameNs ->
                if (lifecycleOwner.lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED)) {
                    val dt = if (lastNs == 0L) 0.016f else ((frameNs - lastNs) / 1_000_000_000f).coerceIn(0.001f, 0.05f)
                    lastNs = frameNs
                    engine.step(dt, beatEnergy)
                    frameTick = frameNs
                } else {
                    lastNs = frameNs
                }
            }
        }
    }

    Box(modifier = modifier.fillMaxSize().background(theme.bgOuter)) {
        if (theme.isLive) {
            Canvas(modifier = Modifier.fillMaxSize()) {
                // Consume frameTick to trigger recomposition draw on active frames
                val t = frameTick
                @Suppress("UNUSED_EXPRESSION")
                t
                engine.draw(this, beatEnergy)
            }
        } else {
            // Subtle beat-reactive ambient corner bloom for static themes
            val bloomColor = dynamicAccent ?: theme.accent
            Canvas(modifier = Modifier.fillMaxSize()) {
                val radius = size.maxDimension * (0.62f + beatEnergy * 0.14f)
                drawCircle(
                    brush = Brush.radialGradient(
                        colors = listOf(
                            bloomColor.copy(alpha = (0.14f + beatEnergy * 0.10f).coerceAtMost(0.30f)),
                            Color.Transparent
                        ),
                        center = Offset(size.width * 0.15f, size.height * 0.08f),
                        radius = radius
                    ),
                    radius = radius,
                    center = Offset(size.width * 0.15f, size.height * 0.08f)
                )
            }
        }
    }
}

private class LiveSceneState(val themeId: String) {
    private val rng = Random(themeId.hashCode())
    private var timeSec = 0f

    // Cosmic Drift entities
    private data class Star(var x: Float, var y: Float, val r: Float, val speed: Float, val phase: Float, val tint: Color)
    private data class Meteor(var x: Float, var y: Float, val vx: Float, val vy: Float, var life: Float, val maxLife: Float, val length: Float)
    private data class Asteroid(
        var x: Float, var y: Float, val vx: Float, val vy: Float,
        val radius: Float, var angle: Float, val spin: Float,
        val vertices: List<Float>, val warmTrail: Boolean
    )
    private data class Spark(var x: Float, var y: Float, val vx: Float, val vy: Float, var life: Float, val color: Color)

    // Cyber Rain entities
    private data class Bokeh(var x: Float, var y: Float, val vx: Float, val vy: Float, val r: Float, val color: Color)
    private data class RainDrop(var x: Float, var y: Float, val len: Float, val speed: Float, val isMagenta: Boolean)

    // Sakura Breeze entities
    private data class Petal(var x: Float, var y: Float, val size: Float, val vy: Float, val phase: Float, var rot: Float, val spin: Float, val tint: Color)
    private data class Mote(var x: Float, var y: Float, val r: Float, val vy: Float, val phase: Float, val color: Color)

    // Abyssal Jellyfish
    private data class Jellyfish(var x: Float, var y: Float, val radius: Float, val phase: Float, val speed: Float, val color: Color)

    private val stars = MutableList(140) {
        val tints = listOf(Color(0xFFFFFFFF), Color(0xFFCFE0FF), Color(0xFFD9CCFF), Color(0xFFA8F0FF))
        Star(
            x = rng.nextFloat(),
            y = rng.nextFloat(),
            r = 0.8f + rng.nextFloat() * 1.9f,
            speed = 0.004f + rng.nextFloat() * 0.018f,
            phase = rng.nextFloat() * 6.28f,
            tint = tints[rng.nextInt(tints.size)]
        )
    }
    private val meteors = mutableListOf<Meteor>()
    private val asteroids = MutableList(5) { spawnAsteroid(initial = true) }
    private val sparks = mutableListOf<Spark>()
    private var meteorCooldown = 1.2f

    private val bokehOrbs = MutableList(14) {
        val c = listOf(Color(0xFF00E5FF), Color(0xFFFF2A85), Color(0xFF8B5CF6))[rng.nextInt(3)]
        Bokeh(rng.nextFloat(), rng.nextFloat(), (rng.nextFloat() - 0.5f) * 0.015f, (rng.nextFloat() - 0.5f) * 0.015f, 48f + rng.nextFloat() * 90f, c)
    }
    private val rainDrops = MutableList(110) {
        RainDrop(rng.nextFloat(), rng.nextFloat(), 28f + rng.nextFloat() * 52f, 0.55f + rng.nextFloat() * 0.65f, rng.nextFloat() < 0.32f)
    }
    private var lightningAlpha = 0f

    private val petals = MutableList(44) {
        val tints = listOf(Color(0xFFFFB7D5), Color(0xFFFF8FB8), Color(0xFFFFD6E8), Color(0xFFFFE5F0))
        Petal(rng.nextFloat(), rng.nextFloat(), 7f + rng.nextFloat() * 8f, 0.035f + rng.nextFloat() * 0.045f, rng.nextFloat() * 6.28f, rng.nextFloat() * 360f, (rng.nextFloat() - 0.5f) * 90f, tints[rng.nextInt(tints.size)])
    }
    private val motes = MutableList(70) {
        val c = when (themeId) {
            "aurora-borealis" -> listOf(Color(0xFF2EF2B8), Color(0xFF72F6DA), Color(0xFFA855F7))[rng.nextInt(3)]
            "sakura-breeze" -> Color(0xFFFFD6A5)
            "solar-ember" -> listOf(Color(0xFFFF6A2B), Color(0xFFFFC247), Color(0xFFFF9248))[rng.nextInt(3)]
            else -> listOf(Color(0xFF24D8FF), Color(0xFF8066FF), Color(0xFF7CE8FF))[rng.nextInt(3)]
        }
        Mote(rng.nextFloat(), rng.nextFloat(), 1.6f + rng.nextFloat() * 3.4f, 0.025f + rng.nextFloat() * 0.09f, rng.nextFloat() * 6.28f, c)
    }
    private val jellies = MutableList(6) {
        val c = if (it % 2 == 0) Color(0xFF24D8FF) else Color(0xFF9C7BFF)
        Jellyfish(0.12f + rng.nextFloat() * 0.76f, rng.nextFloat(), 22f + rng.nextFloat() * 18f, rng.nextFloat() * 6.28f, 0.018f + rng.nextFloat() * 0.018f, c)
    }

    private fun spawnAsteroid(initial: Boolean): Asteroid {
        val fromTop = rng.nextBoolean()
        val x = if (initial) rng.nextFloat() else if (fromTop) rng.nextFloat() * 0.9f else -0.08f
        val y = if (initial) rng.nextFloat() else if (fromTop) -0.08f else rng.nextFloat() * 0.5f
        val verts = List(7) { 0.68f + rng.nextFloat() * 0.42f }
        return Asteroid(
            x = x, y = y,
            vx = 0.032f + rng.nextFloat() * 0.042f,
            vy = 0.048f + rng.nextFloat() * 0.055f,
            radius = 8f + rng.nextFloat() * 11f,
            angle = rng.nextFloat() * 360f,
            spin = (rng.nextFloat() - 0.5f) * 85f,
            vertices = verts,
            warmTrail = rng.nextFloat() < 0.65f
        )
    }

    fun step(dt: Float, energy: Float) {
        timeSec += dt
        when (themeId) {
            "cosmic-drift" -> stepCosmic(dt, energy)
            "aurora-borealis" -> stepMotes(dt, energy, 0.35f)
            "cyber-rain" -> stepCyberRain(dt, energy)
            "sakura-breeze" -> stepSakura(dt, energy)
            "solar-ember" -> stepMotes(dt, energy, 0.85f)
            "abyssal-biolume" -> stepAbyssal(dt, energy)
        }
    }

    private fun stepCosmic(dt: Float, energy: Float) {
        val speedBoost = 1f + energy * 0.65f
        for (s in stars) {
            s.y += s.speed * dt * speedBoost
            s.x -= s.speed * 0.25f * dt * speedBoost
            if (s.y > 1.02f) { s.y = -0.02f; s.x = rng.nextFloat() }
            if (s.x < -0.02f) s.x = 1.02f
        }
        meteorCooldown -= dt
        if (meteorCooldown <= 0f && meteors.size < 3) {
            meteorCooldown = 1.4f + rng.nextFloat() * 2.8f
            meteors.add(
                Meteor(
                    x = 0.2f + rng.nextFloat() * 0.85f,
                    y = rng.nextFloat() * 0.35f,
                    vx = -(0.35f + rng.nextFloat() * 0.25f),
                    vy = 0.25f + rng.nextFloat() * 0.20f,
                    life = 0f,
                    maxLife = 0.7f + rng.nextFloat() * 0.5f,
                    length = 80f + rng.nextFloat() * 70f
                )
            )
        }
        val mIt = meteors.iterator()
        while (mIt.hasNext()) {
            val m = mIt.next()
            m.x += m.vx * dt
            m.y += m.vy * dt
            m.life += dt
            if (m.life >= m.maxLife) mIt.remove()
        }

        for (i in asteroids.indices) {
            val a = asteroids[i]
            a.x += a.vx * dt * speedBoost
            a.y += a.vy * dt * speedBoost
            a.angle += a.spin * dt
            if (sparks.size < 40 && rng.nextFloat() < 0.28f) {
                sparks.add(
                    Spark(
                        x = a.x, y = a.y,
                        vx = -a.vx * 0.35f + (rng.nextFloat() - 0.5f) * 0.04f,
                        vy = -a.vy * 0.35f + (rng.nextFloat() - 0.5f) * 0.04f,
                        life = 1f,
                        color = if (a.warmTrail) Color(0xFFFF9B54) else Color(0xFF56D8FF)
                    )
                )
            }
            if (a.x > 1.15f || a.y > 1.15f) {
                asteroids[i] = spawnAsteroid(initial = false)
            }
        }
        val spIt = sparks.iterator()
        while (spIt.hasNext()) {
            val sp = spIt.next()
            sp.x += sp.vx * dt
            sp.y += sp.vy * dt
            sp.life -= dt * 1.4f
            if (sp.life <= 0f) spIt.remove()
        }
    }

    private fun stepCyberRain(dt: Float, energy: Float) {
        val boost = 1f + energy * 0.45f
        for (b in bokehOrbs) {
            b.x = (b.x + b.vx * dt + 1f) % 1f
            b.y = (b.y + b.vy * dt + 1f) % 1f
        }
        for (d in rainDrops) {
            d.y += d.speed * dt * boost
            d.x -= d.speed * 0.14f * dt * boost
            if (d.y > 1.08f) { d.y = -0.08f; d.x = rng.nextFloat() * 1.15f }
            if (d.x < -0.08f) d.x = 1.08f
        }
        if (energy > 0.62f && lightningAlpha < 0.05f && rng.nextFloat() < 0.14f) {
            lightningAlpha = 0.22f
        }
        lightningAlpha = (lightningAlpha - dt * 1.2f).coerceAtLeast(0f)
    }

    private fun stepSakura(dt: Float, energy: Float) {
        val boost = 1f + energy * 0.40f
        for (p in petals) {
            p.y += p.vy * dt * boost
            p.x += (sin(timeSec * 1.3f + p.phase) * 0.032f + 0.018f) * dt * boost
            p.rot += p.spin * dt
            if (p.y > 1.06f) { p.y = -0.06f; p.x = rng.nextFloat() }
            if (p.x > 1.06f) p.x = -0.06f
        }
        stepMotes(dt, energy, 0.35f)
    }

    private fun stepMotes(dt: Float, energy: Float, energyScale: Float) {
        val boost = 1f + energy * energyScale
        for (m in motes) {
            m.y -= m.vy * dt * boost
            m.x += sin(timeSec * 1.6f + m.phase) * 0.015f * dt
            if (m.y < -0.05f) { m.y = 1.05f; m.x = rng.nextFloat() }
        }
    }

    private fun stepAbyssal(dt: Float, energy: Float) {
        val boost = 1f + energy * 0.45f
        for (j in jellies) {
            val pulse = (sin(timeSec * 2.2f + j.phase) + 1f) * 0.5f
            j.y -= j.speed * (0.5f + pulse * 0.9f) * dt * boost
            j.x += sin(timeSec * 0.7f + j.phase) * 0.012f * dt
            if (j.y < -0.15f) { j.y = 1.15f; j.x = 0.12f + rng.nextFloat() * 0.76f }
        }
        stepMotes(dt, energy, 0.3f)
    }

    fun draw(scope: DrawScope, energy: Float) {
        when (themeId) {
            "cosmic-drift" -> drawCosmic(scope, energy)
            "aurora-borealis" -> drawAurora(scope, energy)
            "cyber-rain" -> drawCyberRain(scope)
            "sakura-breeze" -> drawSakura(scope)
            "solar-ember" -> drawSolarEmber(scope, energy)
            "abyssal-biolume" -> drawAbyssal(scope, energy)
        }
    }

    private fun drawCosmic(scope: DrawScope, energy: Float) = with(scope) {
        // Deep nebula bloom
        drawCircle(
            brush = Brush.radialGradient(
                listOf(Color(0xFF8B7DFF).copy(alpha = 0.14f + energy * 0.08f), Color.Transparent),
                center = Offset(size.width * 0.82f, size.height * 0.16f),
                radius = size.maxDimension * 0.55f
            ),
            radius = size.maxDimension * 0.55f,
            center = Offset(size.width * 0.82f, size.height * 0.16f)
        )
        drawCircle(
            brush = Brush.radialGradient(
                listOf(Color(0xFF38E8FF).copy(alpha = 0.10f + energy * 0.06f), Color.Transparent),
                center = Offset(size.width * 0.14f, size.height * 0.76f),
                radius = size.maxDimension * 0.48f
            ),
            radius = size.maxDimension * 0.48f,
            center = Offset(size.width * 0.14f, size.height * 0.76f)
        )

        // Drifting twinkling stars
        for (s in stars) {
            val twinkle = 0.45f + 0.55f * ((sin(timeSec * 2.4f + s.phase) + 1f) * 0.5f)
            drawCircle(
                color = s.tint.copy(alpha = twinkle * 0.85f),
                radius = s.r,
                center = Offset(s.x * size.width, s.y * size.height)
            )
        }

        // Shooting meteors
        for (m in meteors) {
            val alpha = (1f - (m.life / m.maxLife)).coerceIn(0f, 1f)
            val head = Offset(m.x * size.width, m.y * size.height)
            val tail = Offset(head.x - m.vx * m.length * 1.4f, head.y - m.vy * m.length * 1.4f)
            drawLine(
                brush = Brush.linearGradient(listOf(Color.White.copy(alpha = alpha * 0.9f), Color.Transparent), head, tail),
                start = head, end = tail, strokeWidth = 2.4f, cap = StrokeCap.Round
            )
        }

        // Shedding sparks
        for (sp in sparks) {
            drawCircle(
                color = sp.color.copy(alpha = sp.life.coerceIn(0f, 1f) * 0.75f),
                radius = 2.2f,
                center = Offset(sp.x * size.width, sp.y * size.height)
            )
        }

        // Tumbling faceted rocky asteroids with glowing trails
        for (a in asteroids) {
            val cx = a.x * size.width
            val cy = a.y * size.height
            val trailColor = if (a.warmTrail) Color(0xFFFF8844) else Color(0xFF4CD8FF)
            val tailEnd = Offset(cx - a.vx * 680f, cy - a.vy * 680f)
            drawLine(
                brush = Brush.linearGradient(
                    listOf(trailColor.copy(alpha = 0.42f + energy * 0.2f), Color.Transparent),
                    start = Offset(cx, cy), end = tailEnd
                ),
                start = Offset(cx, cy), end = tailEnd,
                strokeWidth = a.radius * 0.85f, cap = StrokeCap.Round
            )
            rotate(a.angle, pivot = Offset(cx, cy)) {
                val path = Path()
                a.vertices.forEachIndexed { idx, scale ->
                    val theta = (idx.toFloat() / a.vertices.size) * 2.0 * PI
                    val px = cx + cos(theta).toFloat() * a.radius * scale
                    val py = cy + sin(theta).toFloat() * a.radius * scale
                    if (idx == 0) path.moveTo(px, py) else path.lineTo(px, py)
                }
                path.close()
                drawPath(
                    path = path,
                    brush = Brush.linearGradient(
                        listOf(Color(0xFF7884A8), Color(0xFF333B56), Color(0xFF141828)),
                        start = Offset(cx - a.radius, cy - a.radius),
                        end = Offset(cx + a.radius, cy + a.radius)
                    )
                )
            }
        }
    }

    private fun drawAurora(scope: DrawScope, energy: Float) = with(scope) {
        // Static twinkling arctic stars
        for (i in 0 until 95) {
            val s = stars[i]
            val tw = 0.35f + 0.65f * ((sin(timeSec * 1.8f + s.phase) + 1f) * 0.5f)
            drawCircle(Color(0xFFE0FFF8).copy(alpha = tw * 0.72f), s.r * 0.9f, Offset(s.x * size.width, s.y * size.height * 0.7f))
        }

        // 3 flowing sinusoidal aurora curtains
        val boost = 1f + energy * 0.55f
        val ribbons = listOf(
            Triple(0.24f, Color(0xFF2EF2B8), 0.24f),
            Triple(0.36f, Color(0xFF24D8FF), 0.19f),
            Triple(0.47f, Color(0xFFA855F7), 0.17f)
        )
        ribbons.forEachIndexed { idx, (baseY, color, alpha) ->
            val path = Path()
            val yBase = size.height * baseY
            val ribbonH = size.height * 0.22f * boost
            val steps = 20
            for (i in 0..steps) {
                val frac = i.toFloat() / steps
                val x = frac * size.width
                val wave = sin(frac * 5.2f + timeSec * (0.55f + idx * 0.18f) + idx * 1.7f) * 42f +
                    cos(frac * 2.8f - timeSec * 0.38f) * 26f
                val y = yBase + wave
                if (i == 0) path.moveTo(x, y) else path.lineTo(x, y)
            }
            for (i in steps downTo 0) {
                val frac = i.toFloat() / steps
                val x = frac * size.width
                val wave = sin(frac * 5.2f + timeSec * (0.55f + idx * 0.18f) + idx * 1.7f) * 42f
                path.lineTo(x, yBase + wave + ribbonH)
            }
            path.close()
            drawPath(
                path = path,
                brush = Brush.verticalGradient(
                    colors = listOf(Color.Transparent, color.copy(alpha = (alpha * boost).coerceAtMost(0.45f)), Color.Transparent),
                    startY = yBase - 60f,
                    endY = yBase + ribbonH + 60f
                ),
                blendMode = BlendMode.Plus
            )
        }

        // Rising glowing ice motes
        for (i in 0 until 38) {
            val m = motes[i]
            drawCircle(m.color.copy(alpha = 0.55f), m.r, Offset(m.x * size.width, m.y * size.height))
        }
    }

    private fun drawCyberRain(scope: DrawScope) = with(scope) {
        for (b in bokehOrbs) {
            val c = Offset(b.x * size.width, b.y * size.height)
            drawCircle(
                brush = Brush.radialGradient(listOf(b.color.copy(alpha = 0.14f), Color.Transparent), c, b.r),
                radius = b.r, center = c
            )
        }
        if (lightningAlpha > 0.01f) {
            drawRect(Color(0xFF00E5FF).copy(alpha = lightningAlpha))
        }
        for (d in rainDrops) {
            val start = Offset(d.x * size.width, d.y * size.height)
            val end = Offset(start.x - d.len * 0.15f, start.y + d.len)
            val col = if (d.isMagenta) Color(0xFFFF2A85) else Color(0xFF00E5FF)
            drawLine(
                brush = Brush.linearGradient(listOf(Color.Transparent, col.copy(alpha = 0.45f)), start, end),
                start = start, end = end, strokeWidth = 1.6f, cap = StrokeCap.Round
            )
        }
    }

    private fun drawSakura(scope: DrawScope) = with(scope) {
        // Night stars
        for (i in 0 until 45) {
            val s = stars[i]
            val tw = 0.4f + 0.6f * ((sin(timeSec * 1.6f + s.phase) + 1f) * 0.5f)
            drawCircle(Color(0xFFFFEEF6).copy(alpha = tw * 0.65f), s.r * 0.85f, Offset(s.x * size.width, s.y * size.height * 0.55f))
        }
        // Warm upper-right moon halo
        val moonCenter = Offset(size.width * 0.84f, size.height * 0.14f)
        drawCircle(
            brush = Brush.radialGradient(listOf(Color(0xFFFFD6E8).copy(alpha = 0.24f), Color.Transparent), moonCenter, size.width * 0.45f),
            radius = size.width * 0.45f, center = moonCenter
        )
        drawCircle(Color(0xFFFFF0F6).copy(alpha = 0.78f), 22f, moonCenter)

        // Tumbling bezier cherry-blossom petals
        for (p in petals) {
            val cx = p.x * size.width
            val cy = p.y * size.height
            val flip = (0.35f + 0.65f * kotlin.math.abs(cos(timeSec * 1.8f + p.phase)))
            withTransform({
                translate(cx, cy)
                rotate(p.rot)
                scale(1f, flip)
            }) {
                val path = Path().apply {
                    moveTo(0f, -p.size)
                    cubicTo(p.size * 0.9f, -p.size * 0.4f, p.size * 0.7f, p.size * 0.8f, 0f, p.size)
                    cubicTo(-p.size * 0.7f, p.size * 0.8f, -p.size * 0.9f, -p.size * 0.4f, 0f, -p.size)
                    close()
                }
                drawPath(path, p.tint.copy(alpha = 0.68f))
            }
        }

        // Golden fireflies
        for (i in 0 until 22) {
            val m = motes[i]
            val pulse = 0.4f + 0.6f * ((sin(timeSec * 2.5f + m.phase) + 1f) * 0.5f)
            drawCircle(Color(0xFFFFD6A5).copy(alpha = pulse * 0.75f), m.r * 1.1f, Offset(m.x * size.width, m.y * size.height))
        }
    }

    private fun drawSolarEmber(scope: DrawScope, energy: Float) = with(scope) {
        val furnaceAlpha = (0.22f + energy * 0.18f).coerceAtMost(0.45f)
        drawRect(
            brush = Brush.verticalGradient(
                colors = listOf(Color.Transparent, Color(0xFFFF4500).copy(alpha = furnaceAlpha * 0.5f), Color(0xFFFF6A2B).copy(alpha = furnaceAlpha)),
                startY = size.height * 0.45f,
                endY = size.height
            )
        )
        for (m in motes) {
            val flicker = 0.5f + 0.5f * ((sin(timeSec * 6f + m.phase) + 1f) * 0.5f)
            val center = Offset(m.x * size.width, m.y * size.height)
            drawCircle(m.color.copy(alpha = flicker * 0.25f), m.r * 3.2f, center)
            drawCircle(m.color.copy(alpha = flicker * 0.92f), m.r, center)
        }
    }

    private fun drawAbyssal(scope: DrawScope, energy: Float) = with(scope) {
        // 5 swaying underwater light shafts from top
        for (i in 0 until 5) {
            val sway = sin(timeSec * 0.45f + i * 1.1f) * 45f
            val topX = size.width * (0.12f + i * 0.20f) + sway
            val path = Path().apply {
                moveTo(topX - 24f, 0f)
                lineTo(topX + 24f, 0f)
                lineTo(topX + 110f, size.height * 0.78f)
                lineTo(topX - 65f, size.height * 0.78f)
                close()
            }
            drawPath(
                path = path,
                brush = Brush.verticalGradient(
                    listOf(Color(0xFF24D8FF).copy(alpha = 0.08f + energy * 0.04f), Color.Transparent),
                    startY = 0f, endY = size.height * 0.78f
                ),
                blendMode = BlendMode.Plus
            )
        }

        // Pulsing bioluminescent jellyfish with animated tentacles
        for (j in jellies) {
            val cx = j.x * size.width
            val cy = j.y * size.height
            val pulse = sin(timeSec * 2.2f + j.phase)
            val rx = j.radius * (1f + pulse * 0.12f)
            val ry = j.radius * 0.65f * (1f - pulse * 0.08f)

            drawCircle(
                brush = Brush.radialGradient(listOf(j.color.copy(alpha = 0.18f + energy * 0.1f), Color.Transparent), Offset(cx, cy), rx * 2.2f),
                radius = rx * 2.2f, center = Offset(cx, cy)
            )
            drawArc(
                color = j.color.copy(alpha = 0.42f),
                startAngle = 180f, sweepAngle = 180f, useCenter = true,
                topLeft = Offset(cx - rx, cy - ry),
                size = Size(rx * 2f, ry * 2f)
            )
            // 5 swaying bezier tentacles
            for (t in -2..2) {
                val startX = cx + t * (rx * 0.34f)
                val wave = sin(timeSec * 2.8f + j.phase + t * 0.8f) * 10f
                val tentacle = Path().apply {
                    moveTo(startX, cy)
                    quadraticBezierTo(startX + wave, cy + j.radius * 1.0f, startX - wave * 0.7f, cy + j.radius * 2.0f)
                }
                drawPath(tentacle, j.color.copy(alpha = 0.32f), style = Stroke(width = 1.6f, cap = StrokeCap.Round))
            }
        }

        // Glowing plankton motes
        for (m in motes) {
            val glow = 0.4f + 0.6f * ((sin(timeSec * 2.1f + m.phase) + 1f) * 0.5f)
            drawCircle(m.color.copy(alpha = glow * 0.65f), m.r * 0.85f, Offset(m.x * size.width, m.y * size.height))
        }
    }
}
