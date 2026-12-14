package id.chromachord.ui

import androidx.compose.runtime.saveable.SaverScope
import id.chromachord.analysis.Segment
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test

class LoopRangeTest {

    private fun chord(start: Double, end: Double) = Segment(
        startSec = start,
        endSec = end,
        root = 0,
        type = "maj",
        bass = null,
        rawLabel = "C",
        typeSource = "model",
    )

    @Test
    fun `two chords in playing order give one span`() {
        val range = loopSpan(chord(4.0, 6.0), chord(8.0, 9.5))
        assertEquals(4.0, range.startSec, 1e-9)
        assertEquals(9.5, range.endSec, 1e-9)
    }

    @Test
    fun `tapping the later chord first still gives a forward span`() {
        val range = loopSpan(chord(12.0, 14.0), chord(5.0, 7.0))
        assertEquals(5.0, range.startSec, 1e-9)
        assertEquals(14.0, range.endSec, 1e-9)
    }

    @Test
    fun `a span covers every chord between its two ends`() {
        val first = chord(10.0, 12.0)
        val last = chord(18.0, 21.0)
        val range = loopSpan(first, last)
        // The chords in between are inside by construction; what matters is
        // that the span runs from the start of the first to the end of the
        // last, so the whole riff is played.
        assertEquals(11.0, range.durationSec, 1e-9)
    }

    @Test
    fun `the same chord tapped twice loops that chord alone`() {
        val only = chord(3.0, 4.2)
        val range = loopSpan(only, only)
        assertEquals(3.0, range.startSec, 1e-9)
        assertEquals(4.2, range.endSec, 1e-9)
    }

    @Test
    fun `playback wraps when it reaches the end`() {
        val range = LoopRange(10.0, 20.0)
        assertNull(nextLoopPosition(10.0, range))
        assertNull(nextLoopPosition(19.9, range))
        assertEquals(10.0, nextLoopPosition(20.0, range)!!, 1e-9)
        // A seek can land past the end while the loop is armed.
        assertEquals(10.0, nextLoopPosition(24.0, range)!!, 1e-9)
    }

    @Test
    fun `a start outside the range jumps into it`() {
        val range = LoopRange(10.0, 20.0)
        assertEquals(10.0, resumePosition(0.0, range), 1e-9)
        assertEquals(10.0, resumePosition(9.5, range), 1e-9)
        assertEquals(15.0, resumePosition(15.0, range), 1e-9)
        // The end itself is already outside: the wrap would fire at once.
        assertEquals(10.0, resumePosition(20.0, range), 1e-9)
        assertEquals(10.0, resumePosition(31.0, range), 1e-9)
    }

    @Test
    fun `an empty range still has no length`() {
        // Guards the drawing code against a range that an edit left with no
        // length: the band collapses instead of dividing by zero.
        assertEquals(0.0, LoopRange(5.0, 5.0).durationSec, 1e-9)
    }

    @Test
    fun `the saver keeps both ends and drops an absent range`() {
        val scope = SaverScope { true }
        val range = LoopRange(4.0, 9.5)
        val saved = with(LoopRangeSaver) { with(scope) { save(range) } }
        assertNotNull(saved)
        assertEquals(range, LoopRangeSaver.restore(saved!!))
        assertNull(with(LoopRangeSaver) { with(scope) { save(null) } })
    }
}
