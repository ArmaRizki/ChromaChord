package id.chromachord.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.drag
import androidx.compose.foundation.layout.height
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlin.math.max

/**
 * The whole song as one bar, with the loop span shaded on it.
 *
 * Drawn by hand rather than with `Slider` because the loop needs a band under
 * the thumb, and because a `Slider` takes its value as a parameter: at 30 Hz
 * that recomposes the player bar on every position read. Here the position
 * comes in as a lambda and is read in the draw phase, so playback moves a thumb
 * and nothing else.
 */
@Composable
fun SongTimeline(
    position: () -> Float,
    duration: Float,
    loop: LoopRange?,
    enabled: Boolean,
    contentDescription: String,
    onScrub: (Float?) -> Unit,
    onSeek: (Float) -> Unit,
    modifier: Modifier = Modifier,
    height: Dp = 40.dp,
) {
    val primary = MaterialTheme.colorScheme.primary
    val surface = MaterialTheme.colorScheme.surface
    val onSurface = MaterialTheme.colorScheme.onSurface

    // Parent recompositions hand over new lambdas every time; the draw and the
    // gesture must see the latest one instead of a captured copy.
    val positionNow = rememberUpdatedState(position)
    val scrubNow = rememberUpdatedState(onScrub)
    val seekNow = rememberUpdatedState(onSeek)
    val durationNow = rememberUpdatedState(duration)

    // Quantised to a percent so TalkBack's value changes rarely; a raw float
    // would invalidate the semantics node on every frame.
    val progress by remember(duration) {
        derivedStateOf {
            if (duration <= 0f) 0f else (position().coerceIn(0f, duration) / duration * 100f).toInt() / 100f
        }
    }

    Canvas(
        modifier
            .height(height)
            .semantics {
                this.contentDescription = contentDescription
                progressBarRangeInfo = ProgressBarRangeInfo(progress, 0f..1f)
            }
            .pointerInput(enabled, duration) {
                if (!enabled || duration <= 0f) return@pointerInput
                awaitEachGesture {
                    val down = awaitFirstDown(requireUnconsumed = false)
                    down.consume()

                    fun secondsAt(x: Float): Float =
                        (x / size.width).coerceIn(0f, 1f) * durationNow.value

                    // The thumb follows the finger without seeking the player:
                    // a seek per pixel would make the audio stutter.
                    scrubNow.value(secondsAt(down.position.x))
                    var lastX = down.position.x
                    drag(down.id) { change ->
                        lastX = change.position.x
                        scrubNow.value(secondsAt(lastX))
                        change.consume()
                    }
                    scrubNow.value(null)
                    seekNow.value(secondsAt(lastX))
                }
            },
    ) {
        val trackHeight = 10.dp.toPx()
        val top = (size.height - trackHeight) / 2f
        val corner = CornerRadius(trackHeight / 2f, trackHeight / 2f)
        val trackColor = if (enabled) onSurface.copy(alpha = 0.12f) else onSurface.copy(alpha = 0.06f)

        drawRoundRect(trackColor, Offset(0f, top), Size(size.width, trackHeight), corner)

        val total = duration
        if (total <= 0f) return@Canvas

        loop?.let { range ->
            val from = (range.startSec / total).toFloat().coerceIn(0f, 1f) * size.width
            val to = (range.endSec / total).toFloat().coerceIn(0f, 1f) * size.width
            // A one-chord loop can be a few seconds on a long song; keep the
            // band wide enough to see at all.
            val bandWidth = max(to - from, trackHeight)
            drawRoundRect(
                color = primary.copy(alpha = 0.20f),
                topLeft = Offset(from, top),
                size = Size(bandWidth, trackHeight),
                cornerRadius = corner,
            )
            val edge = 2.dp.toPx()
            drawLine(
                color = primary.copy(alpha = 0.55f),
                start = Offset(from, top),
                end = Offset(from, top + trackHeight),
                strokeWidth = edge,
            )
            drawLine(
                color = primary.copy(alpha = 0.55f),
                start = Offset(to, top),
                end = Offset(to, top + trackHeight),
                strokeWidth = edge,
            )
        }

        val fraction = (positionNow.value() / total).coerceIn(0f, 1f)
        val played = fraction * size.width
        if (played > 0f) {
            drawRoundRect(
                color = if (enabled) primary else onSurface.copy(alpha = 0.3f),
                topLeft = Offset(0f, top),
                size = Size(played, trackHeight),
                cornerRadius = corner,
            )
        }

        // The knob: a surface-coloured disc inside a coloured ring, so it reads
        // against both the played and the unplayed part of the track.
        val radius = 8.dp.toPx()
        val centreX = played.coerceIn(radius, max(radius, size.width - radius))
        val centre = Offset(centreX, size.height / 2f)
        drawCircle(color = if (enabled) primary else onSurface.copy(alpha = 0.4f), radius = radius, center = centre)
        drawCircle(color = surface, radius = radius - 2.5.dp.toPx(), center = centre)
    }
}
