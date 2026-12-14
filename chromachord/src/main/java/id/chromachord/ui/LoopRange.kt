package id.chromachord.ui

import androidx.compose.runtime.saveable.listSaver
import id.chromachord.analysis.Segment
import kotlin.math.max
import kotlin.math.min

/**
 * A span of the song that plays over and over.
 *
 * The range always runs forward: [loopSpan] sorts the two chords the user tapped,
 * so tapping the start chord after the end chord still gives a playable range.
 */
data class LoopRange(val startSec: Double, val endSec: Double) {
    val durationSec: Double get() = (endSec - startSec).coerceAtLeast(0.0)
}

/** The span two chords cover, whichever order they were tapped in. */
fun loopSpan(a: Segment, b: Segment): LoopRange = LoopRange(
    startSec = min(a.startSec, b.startSec),
    endSec = max(a.endSec, b.endSec),
)

/**
 * Where playback must go when it has reached the end of [range].
 *
 * `null` means "let it play on". A position past the end also wraps, because a
 * seek can land beyond it while the loop is armed.
 */
fun nextLoopPosition(positionSec: Double, range: LoopRange): Double? =
    if (positionSec >= range.endSec) range.startSec else null

/**
 * Where a start request should begin when [range] is armed.
 *
 * Playing from outside the range would loop nothing until the playhead came
 * back around, so a start outside it jumps to the loop's beginning.
 */
fun resumePosition(positionSec: Double, range: LoopRange): Double =
    if (positionSec < range.startSec || positionSec >= range.endSec) {
        range.startSec
    } else {
        positionSec
    }

/** Survives rotation; `LoopRange` itself is not a type the Bundle saver knows. */
val LoopRangeSaver = listSaver<LoopRange?, Double>(
    save = { range -> if (range == null) emptyList() else listOf(range.startSec, range.endSec) },
    restore = { values -> if (values.size == 2) LoopRange(values[0], values[1]) else null },
)
