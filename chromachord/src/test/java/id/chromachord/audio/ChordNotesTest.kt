package id.chromachord.audio

import id.chromachord.analysis.Diagram
import id.chromachord.analysis.Report
import id.chromachord.analysis.Segment
import id.chromachord.analysis.Voicing
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ChordNotesTest {
    private fun segment(root: Int = 0, type: String = "Maj", bass: Int? = null) = Segment(
        startSec = 0.0,
        endSec = 2.0,
        root = root,
        type = type,
        bass = bass,
        rawLabel = "raw",
        typeSource = "exact",
    )

    private fun reportWith(segment: Segment, frets: IntArray, capo: Int = 0) = Report(
        durationSec = 2.0,
        segments = listOf(segment),
        diagrams = listOf(
            Diagram(
                root = segment.root,
                type = segment.type,
                bass = segment.bass,
                capo = capo,
                voicings = listOf(
                    Voicing(
                        frets = frets,
                        minFret = 0,
                        maxFret = 3,
                        fingers = 3,
                        barre = null,
                        cost = 0.0,
                    ),
                ),
            ),
        ),
    )

    @Test
    fun `diagram frets plus capo become sounding pitches`() {
        val segment = segment(root = 0, type = "Maj")
        val notes = ChordNotes.forSegment(segment, reportWith(segment, intArrayOf(-1, 3, 2, 0, 1, 0), capo = 2))
        // Standard tuning low to high, capo 2, string 1 muted: D3 F#3 A3 D4 F#4.
        assertEquals(listOf(50, 54, 57, 62, 66), notes.map { it.midi })
        assertEquals(listOf(0, 22, 44, 66, 88), notes.map { it.delayMs })
    }

    @Test
    fun `without a diagram the quality intervals are used`() {
        val notes = ChordNotes.forSegment(segment(root = 0, type = "Maj"), Report(2.0, emptyList(), emptyList()))
        assertEquals(listOf(48, 52, 55), notes.map { it.midi })
    }

    @Test
    fun `a slash bass is sounded below the chord`() {
        val notes = ChordNotes.forSegment(segment(root = 9, type = "min", bass = 4), Report(2.0, emptyList(), emptyList()))
        assertEquals(listOf(40, 57, 60, 64), notes.map { it.midi })
        assertTrue(notes.zipWithNext().all { (a, b) -> a.delayMs < b.delayMs })
    }

    @Test
    fun `a no-chord segment has no preview notes`() {
        assertTrue(ChordNotes.forSegment(segment(root = 127), Report(2.0, emptyList(), emptyList())).isEmpty())
    }
}
