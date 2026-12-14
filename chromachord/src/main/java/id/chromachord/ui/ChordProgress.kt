package id.chromachord.ui

import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.height
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/**
 * The bar that fills while a chord plays.
 *
 * The progress is a lambda, not a value: the playback clock updates many times
 * a second, and reading it here (in the draw phase) repaints one small bar
 * instead of recomposing the whole chart.
 */
@Composable
fun ChordProgressBar(
    progress: () -> Float,
    modifier: Modifier = Modifier,
    height: Dp = 3.dp,
    glow: Boolean = true,
) {
    val fill = MaterialTheme.colorScheme.primary
    val track = fill.copy(alpha = 0.16f)
    val halo = fill.copy(alpha = 0.55f)

    Canvas(modifier.height(height)) {
        val h = size.height
        val corner = CornerRadius(h / 2, h / 2)
        drawRoundRect(track, cornerRadius = corner)

        val played = progress().coerceIn(0f, 1f)
        if (played <= 0f) return@Canvas
        val width = size.width * played
        drawRoundRect(fill, size = Size(width, h), cornerRadius = corner)

        if (glow && width > h) {
            // A soft edge rather than a hard stop, so the bar reads as a light
            // travelling along the block. Stops must be ascending.
            val head = width / size.width
            val tail = ((width - h * 2) / size.width).coerceIn(0f, head)
            drawRect(
                brush = Brush.horizontalGradient(
                    0f to Color.Transparent,
                    tail to Color.Transparent,
                    head to halo,
                    1f to Color.Transparent,
                ),
            )
        }
    }
}

/**
 * A slow breathing glow for the block that is playing.
 *
 * Returns a lambda so the animated value is read in the draw phase. While
 * paused the glow holds a steady mid value instead of running a transition,
 * which is both calmer and cheaper.
 */
@Composable
fun rememberChordPulse(active: Boolean): () -> Float {
    if (!active) return { 0.45f }
    val transition = rememberInfiniteTransition(label = "chord-pulse")
    val alpha: State<Float> = transition.animateFloat(
        initialValue = 0.35f,
        targetValue = 1f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 1600, easing = FastOutSlowInEasing),
            repeatMode = RepeatMode.Reverse,
        ),
        label = "chord-glow",
    )
    return { alpha.value }
}

/**
 * A glowing frame drawn over a rounded block.
 *
 * Two strokes stand in for a blur, which Compose does not have: a wide faint one
 * for the halo and a narrow brighter one for the light itself. They are drawn
 * after the content, because a card paints its own background on top of anything
 * behind it, and inset so the block's clip keeps them inside its rounded corners.
 */
fun Modifier.chordGlow(
    corner: Dp,
    color: Color,
    pulse: () -> Float,
): Modifier = drawWithContent {
    drawContent()
    val amount = pulse().coerceIn(0f, 1f)
    val radius = CornerRadius(corner.toPx(), corner.toPx())

    val haloWidth = 7.dp.toPx()
    val haloInset = haloWidth / 2
    drawRoundRect(
        color = color.copy(alpha = 0.10f + 0.10f * amount),
        topLeft = Offset(haloInset, haloInset),
        size = Size(size.width - haloWidth, size.height - haloWidth),
        cornerRadius = radius,
        style = Stroke(width = haloWidth),
    )

    val lineWidth = 2.5.dp.toPx()
    val lineInset = lineWidth / 2
    drawRoundRect(
        color = color.copy(alpha = 0.30f + 0.45f * amount),
        topLeft = Offset(lineInset, lineInset),
        size = Size(size.width - lineWidth, size.height - lineWidth),
        cornerRadius = radius,
        style = Stroke(width = lineWidth),
    )
}
