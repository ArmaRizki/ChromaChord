package id.chromachord.analysis

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The display names the chart draws.
 *
 * The type strings are the ones `ct-taxonomy` writes into the report; this
 * list mirrors `ChordType::ALL` in `chordcore/crates/ct-taxonomy`. A type that
 * arrives without a suffix would be drawn as raw text, so every one of them is
 * pinned here.
 */
class NamingTest {

    private val types = listOf(
        "Maj", "min", "7", "Maj7", "min7", "dim", "dim7", "aug", "sus4",
        "1+2+5", "1+5", "1+8", "min7b5", "Maj6", "min6", "Maj9", "min9",
        "7/13", "7/9", "11", "13", "Maj7#11", "min11", "minAdd9", "MajAdd9", "minMaj7",
        "minMaj9", "6/9", "7sus4", "7b5", "7#11", "7b9", "7b13", "7#9",
        "Maj7aug", "7aug",
    )

    private val suffixes = mapOf(
        "Maj" to "",
        "min" to "m",
        "7" to "7",
        "Maj7" to "maj7",
        "min7" to "m7",
        "dim" to "dim",
        "dim7" to "dim7",
        "aug" to "aug",
        "sus4" to "sus4",
        "1+2+5" to "(1+2+5)",
        "1+5" to "5",
        "1+8" to "8",
        "min7b5" to "m7b5",
        "Maj6" to "6",
        "min6" to "m6",
        "Maj9" to "maj9",
        "min9" to "m9",
        "7/13" to "7/13",
        "7/9" to "7/9",
        "11" to "11",
        "13" to "13",
        "Maj7#11" to "maj7#11",
        "min11" to "m11",
        "minAdd9" to "m(add9)",
        "MajAdd9" to "add9",
        "minMaj7" to "mMaj7",
        "minMaj9" to "mMaj9",
        "6/9" to "6/9",
        "7sus4" to "7sus4",
        "7b5" to "7b5",
        "7#11" to "7#11",
        "7b9" to "7b9",
        "7b13" to "7b13",
        "7#9" to "7#9",
        "Maj7aug" to "maj7#5",
        "7aug" to "7#5",
    )

    private fun segment(root: Int, type: String, bass: Int? = null) = Segment(
        startSec = 0.0,
        endSec = 1.0,
        root = root,
        type = type,
        bass = bass,
        rawLabel = "raw",
        typeSource = "exact",
    )

    @Test
    fun `there are thirty six types plus the sentinel`() {
        assertEquals(36, types.size)
        assertEquals(36, types.toSet().size)
    }

    @Test
    fun `the picker list is the engine order`() {
        // `ALL_CHORD_TYPES` drives the edit sheet; a type missing there could
        // never be chosen by hand.
        assertEquals(types, ALL_CHORD_TYPES)
    }

    @Test
    fun `every type has a suffix`() {
        // `typeSuffix` falls through to the raw type for anything it has not
        // been taught; nothing in the taxonomy may reach that branch.
        assertEquals(types.toSet(), suffixes.keys)
    }

    @Test
    fun `suffixes match the app's spelling`() {
        for ((type, suffix) in suffixes) {
            assertEquals("suffix for $type", suffix, typeSuffix(type))
        }
    }

    @Test
    fun `the no-chord sentinel has no suffix`() {
        assertEquals("", typeSuffix("N.C."))
    }

    @Test
    fun `extended dictionary qualities keep their spelling`() {
        assertEquals("C11", segment(0, "11").displayName)
        assertEquals("C13", segment(0, "13").displayName)
        assertEquals("A#13", segment(10, "13").displayName)
    }

    @Test
    fun `display names carry the root`() {
        assertEquals("C", segment(0, "Maj").displayName)
        assertEquals("Am", segment(9, "min").displayName)
        assertEquals("F#m7", segment(6, "min7").displayName)
        assertEquals("A#maj7#11", segment(10, "Maj7#11").displayName)
        assertEquals("Dm(add9)", segment(2, "minAdd9").displayName)
    }

    @Test
    fun `a slash bass is only shown when it differs from the root`() {
        assertEquals("C/E", segment(0, "Maj", bass = 4).displayName)
        assertEquals("Am/C", segment(9, "min", bass = 0).displayName)
        // A bass on the root is the same chord written twice.
        assertEquals("C", segment(0, "Maj", bass = 0).displayName)
    }

    @Test
    fun `an out-of-range root is drawn as no chord`() {
        assertEquals("No chord", segment(-1, "Maj").displayName)
        assertEquals("No chord", segment(12, "Maj").displayName)
        assertTrue(segment(-1, "Maj").isNoChord)
        assertFalse(segment(0, "Maj").isNoChord)
    }

    @Test
    fun `the no-chord preview skips silent segments`() {
        val json = """
            {
              "version": 3,
              "audio": { "durationSec": 8.0, "sampleRate": 22050, "channels": 1 },
              "segments": [
                {
                  "startSec": 0.0, "endSec": 4.0, "root": 127, "type": "Maj",
                  "bass": null, "rawLabel": "N.C.", "typeSource": "exact"
                },
                {
                  "startSec": 4.0, "endSec": 8.0, "root": 0, "type": "Maj",
                  "bass": null, "rawLabel": "C:maj", "typeSource": "exact"
                }
              ]
            }
        """.trimIndent()
        val report = Report.parse(json)
        assertTrue(report.segments[0].isNoChord)
        assertEquals("No chord", report.segments[0].displayName)
        assertEquals("1 chord · C", report.preview())
    }
}
