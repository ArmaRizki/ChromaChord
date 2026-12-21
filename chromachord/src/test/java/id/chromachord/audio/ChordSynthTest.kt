package id.chromachord.audio

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.abs
import kotlin.math.max

class ChordSynthTest {
    private val chord = listOf(
        ChordNote(48, 0),
        ChordNote(52, 22),
        ChordNote(55, 44),
    )

    @Test
    fun `no notes render no samples`() {
        assertEquals(0, ChordSynth.render(emptyList()).size)
    }

    @Test
    fun `a chord renders audible deterministic mono pcm`() {
        val first = ChordSynth.render(chord)
        val second = ChordSynth.render(chord)
        assertTrue(first.size > ChordSynth.SAMPLE_RATE)
        assertArrayEquals(first, second)
        val peak = first.maxOf { abs(it.toInt()) }
        assertTrue("expected audible output, peak=$peak", peak > 3_000)
        assertTrue("samples must not clip, peak=$peak", peak <= Short.MAX_VALUE.toInt())
    }

    @Test
    fun `the preview fades out to near silence`() {
        val pcm = ChordSynth.render(chord)
        val last = abs(pcm.last().toInt())
        val tailPeak = pcm.takeLast(32).maxOf { abs(it.toInt()) }
        assertTrue("last sample=$last tail=$tailPeak", max(last, tailPeak) < 200)
    }
}
