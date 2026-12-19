package tv.lounge.feature.home

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathMeasure
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.tv.material3.Text
import tv.lounge.design.LoungeTheme

/** The name the app goes by on screen. */
internal const val BRAND_FIRST = "Aegis"
internal const val BRAND_SECOND = "Lounge"

/** aegis.tv's accent, Aegis Cyan, which the inner shield, the chevron and the name's second word wear. */
internal val AegisCyan = Color(0xFF22D3EE)
private val SilverTop = Color(0xFFF4F6F8)
private val SilverMid = Color(0xFFAEB8C4)
private val SilverBase = Color(0xFF6B7684)

/** The emblem's own box, which every path below is drawn in. */
private const val BOX_W = 120f
private const val BOX_H = 140f

/** The animated logo's loop, and when the intro that plays once comes to rest. */
private const val LOOP_S = 6f
private const val SETTLED_S = 4.4f
private const val LAP_S = 2.2f
private val Ease = CubicBezierEasing(0.22f, 0.8f, 0.24f, 1f)

/** The train's four carriages, as parts of the inner shield's length: where each starts and ends. */
private val CARRIAGES = floatArrayOf(0f, .05f, .062f, .112f, .124f, .174f, .186f, .256f)

private val rim = Path().apply {
    moveTo(60f, 10f); lineTo(108f, 24f); lineTo(108f, 62f)
    cubicTo(108f, 96f, 88f, 120f, 60f, 132f)
    cubicTo(32f, 120f, 12f, 96f, 12f, 62f)
    lineTo(12f, 24f); close()
}
private val inner = Path().apply {
    moveTo(60f, 24f); lineTo(96f, 34f); lineTo(96f, 62f)
    cubicTo(96f, 88f, 81f, 106f, 60f, 116f)
    cubicTo(39f, 106f, 24f, 88f, 24f, 62f)
    lineTo(24f, 34f); close()
}
private val letter = Path().apply {
    moveTo(60f, 0f); lineTo(91f, 100f); lineTo(77f, 100f); lineTo(60f, 46f)
    lineTo(43f, 100f); lineTo(29f, 100f); close()
}
private val chevron = Path().apply {
    moveTo(49f, 84f); lineTo(60f, 74f); lineTo(71f, 84f); lineTo(71f, 92f)
    lineTo(60f, 82f); lineTo(49f, 92f); close()
}
private val silver = Brush.verticalGradient(0f to SilverTop, 0.55f to SilverMid, 1f to SilverBase, startY = 0f, endY = BOX_H)

/** How far along [from]..[to] seconds the clock [t] is, eased, from 0 to 1. */
private fun phase(t: Float, from: Float, to: Float, easing: Boolean = true): Float {
    val p = ((t - from) / (to - from)).coerceIn(0f, 1f)
    return if (easing) Ease.transform(p) else p
}

/** How the logo stands [t] seconds into its loop. */
private class Frame(val t: Float) {
    val rim = phase(t, 0f, 1.4f)
    val track = phase(t, 0.8f, 2.0f)
    val letter = phase(t, 1.3f, 2.3f)
    val trains = when {
        t < 1.8f -> 0f
        t < LOOP_S * 0.38f -> phase(t, LOOP_S * 0.30f, LOOP_S * 0.38f, easing = false)
        t < LOOP_S * 0.88f -> 1f
        else -> 1f - phase(t, LOOP_S * 0.88f, LOOP_S, easing = false)
    }

    /** The chevron's size: from 0.3, past 1.18, and back to 1. */
    val chevron: Float = when {
        t < 2.2f -> 0f
        t < 2.65f -> 0.3f + 0.88f * phase(t, 2.2f, 2.65f)
        else -> 1.18f - 0.18f * phase(t, 2.65f, 3.0f)
    }
    val light = phase(t, 2.2f, 3.0f)
    val streaks = if (t in 2.4f..3.1f) 1f - phase(t, 2.4f, 3.1f, easing = false) else 0f
    val streakReach = phase(t, 2.4f, 3.1f)
    val word = phase(t, 2.6f, 3.6f)
    val shine = if (t in 3.5f..4.4f) phase(t, 3.5f, 4.4f, easing = false) else -1f
    val fade = 1f - phase(t, 5.4f, LOOP_S, easing = false)

    companion object {
        /** The logo finished and at rest, as reduced motion shows it. */
        val Still = Frame(SETTLED_S)
    }
}

/** Part of [path] from [start] to [stop], as parts of its length, wrapping past its end. */
private fun DrawScope.drawPart(measure: PathMeasure, start: Float, stop: Float, color: Color, width: Float, alpha: Float) {
    val length = measure.length
    val out = Path()
    val a = ((start % 1f) + 1f) % 1f
    val b = a + (stop - start)
    if (b <= 1f) {
        measure.getSegment(a * length, b * length, out, true)
    } else {
        measure.getSegment(a * length, length, out, true)
        measure.getSegment(0f, (b - 1f) * length, out, true)
    }
    drawPath(out, color, alpha = alpha, style = Stroke(width = width, cap = StrokeCap.Round, join = StrokeJoin.Round))
}

/** A glowing stroke: two soft passes under the line, cheaper on a TV than a blur. */
private fun DrawScope.glowPart(measure: PathMeasure, start: Float, stop: Float, width: Float, alpha: Float) {
    drawPart(measure, start, stop, AegisCyan, width * 3.2f, alpha * 0.12f)
    drawPart(measure, start, stop, AegisCyan, width * 2f, alpha * 0.22f)
    drawPart(measure, start, stop, AegisCyan, width, alpha)
}

/** Draws the emblem as it stands at [frame], in the emblem's own box. */
private fun DrawScope.emblem(frame: Frame, rimMeasure: PathMeasure, innerMeasure: PathMeasure) {
    val k = size.height / BOX_H
    scale(k, k, pivot = Offset.Zero) {
        val fade = frame.fade
        // The accent light behind the emblem, gently breathing once it is up.
        if (frame.light > 0f) {
            val breath = 0.85f + 0.15f * kotlin.math.sin(frame.t * 2.6f)
            drawCircle(Brush.radialGradient(listOf(AegisCyan.copy(alpha = 0.10f * frame.light * breath * fade), Color.Transparent), center = Offset(60f, 70f), radius = 80f), radius = 80f, center = Offset(60f, 70f))
        }
        // The silver rim draws in.
        if (frame.rim > 0f) {
            val out = Path()
            rimMeasure.getSegment(0f, rimMeasure.length * frame.rim, out, true)
            drawPath(out, silver, alpha = fade, style = Stroke(width = 10f, join = StrokeJoin.Round))
        }
        // The inner shield draws in as a dim track.
        if (frame.track > 0f) drawPart(innerMeasure, 0f, frame.track.coerceAtMost(0.9999f), AegisCyan, 3f, 0.32f * fade)
        // Two trains run the track, opposite each other.
        if (frame.trains > 0f) {
            for (lead in floatArrayOf(0f, 0.5f)) {
                val at = frame.t / LAP_S + lead
                for (i in CARRIAGES.indices step 2) glowPart(innerMeasure, at + CARRIAGES[i], at + CARRIAGES[i + 1], 3.4f, frame.trains * fade)
            }
        }
        // The A rises into place.
        if (frame.letter > 0f) {
            val s = 0.9f + 0.1f * frame.letter
            translate(top = 14f * (1f - frame.letter)) {
                scale(s, s, pivot = Offset(60f, 100f)) {
                    drawPath(letter, silver, alpha = frame.letter * fade)
                    // A white shine sweeps across it.
                    if (frame.shine >= 0f) {
                        clipPath(letter) {
                            val x = -40f + 200f * frame.shine
                            drawRect(Brush.linearGradient(listOf(Color.Transparent, Color.White.copy(alpha = 0.85f * fade), Color.Transparent), start = Offset(x - 22f, 0f), end = Offset(x + 22f, 30f)))
                        }
                    }
                }
            }
        }
        // The chevron pops in and settles.
        if (frame.chevron > 0f) {
            scale(frame.chevron, frame.chevron, pivot = Offset(60f, 83f)) {
                drawPath(chevron, AegisCyan.copy(alpha = 0.25f * fade), style = Stroke(width = 4f, join = StrokeJoin.Round))
                drawPath(chevron, AegisCyan, alpha = fade)
            }
        }
        // Three short streaks flash out to the right.
        if (frame.streaks > 0f) {
            for ((i, y) in floatArrayOf(52f, 66f, 80f).withIndex()) {
                val from = 112f + i * 3f
                drawLine(AegisCyan.copy(alpha = frame.streaks * fade), Offset(from, y), Offset(from + 4f + 22f * frame.streakReach, y), strokeWidth = 2f, cap = StrokeCap.Round)
            }
        }
    }
}

/**
 * The clock of the animated logo in seconds: it loops every six seconds when [loop], and otherwise
 * plays once and comes to rest. Under reduced motion it stands still, finished.
 */
@Composable
private fun rememberLogoClock(loop: Boolean): State<Float> {
    val reduced = LoungeTheme.motion.reducedMotion
    val clock = remember { Animatable(if (reduced) SETTLED_S else 0f) }
    LaunchedEffect(reduced, loop) {
        if (reduced) return@LaunchedEffect clock.snapTo(SETTLED_S)
        clock.snapTo(0f)
        if (loop) {
            clock.animateTo(LOOP_S, infiniteRepeatable(tween((LOOP_S * 1000).toInt(), easing = LinearEasing), RepeatMode.Restart))
        } else {
            clock.animateTo(SETTLED_S, tween((SETTLED_S * 1000).toInt(), easing = LinearEasing))
        }
    }
    return remember { object : State<Float> { override val value get() = clock.value } }
}

/** The A-shield, flat and still: a silver rim, a cyan inner shield, a silver A and a cyan chevron for its bar. */
@Composable
internal fun AegisMark(height: Dp, modifier: Modifier = Modifier) {
    AnimatedAegisMark(height, remember { mutableFloatStateOf(SETTLED_S) }, modifier)
}

/** The A-shield as it stands at [clock] seconds into the animated logo. */
@Composable
private fun AnimatedAegisMark(height: Dp, clock: State<Float>, modifier: Modifier = Modifier) {
    val rimMeasure = remember { PathMeasure().apply { setPath(rim, false) } }
    val innerMeasure = remember { PathMeasure().apply { setPath(inner, false) } }
    Canvas(modifier.height(height).width(height * (BOX_W / BOX_H))) {
        emblem(Frame(clock.value), rimMeasure, innerMeasure)
    }
}

/**
 * The emblem with "Aegis Lounge" beside it, the second word in the accent as aegis.tv's ".tv" is.
 * When [animated], it plays the aegis.tv animated logo: once and then at rest, or over and over
 * when [loop].
 */
@Composable
internal fun AegisLockup(markHeight: Dp, gap: Dp, style: TextStyle, color: Color, modifier: Modifier = Modifier, animated: Boolean = true, loop: Boolean = false) {
    val clock = if (animated) rememberLogoClock(loop) else remember { mutableFloatStateOf(SETTLED_S) }
    Row(modifier, verticalAlignment = Alignment.CenterVertically) {
        AnimatedAegisMark(markHeight, clock)
        Spacer(Modifier.width(gap))
        Text(
            buildAnnotatedString {
                append(BRAND_FIRST)
                append(' ')
                withStyle(SpanStyle(color = AegisCyan)) { append(BRAND_SECOND) }
            },
            style = style,
            color = color,
            maxLines = 1,
            softWrap = false,
            modifier = Modifier.graphicsLayer {
                // The name rises and fades in as the chevron settles, and goes with the rest at the end.
                val frame = Frame(clock.value)
                alpha = frame.word * frame.fade
                translationY = 16.dp.toPx() * (1f - frame.word)
                // Its spacing closes up as it comes, drawn here as a squeeze so the row never reflows.
                scaleX = 1f + 0.12f * (1f - frame.word)
                transformOrigin = androidx.compose.ui.graphics.TransformOrigin(0f, 0.5f)
            },
        )
    }
}
