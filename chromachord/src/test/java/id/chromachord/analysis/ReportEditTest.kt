package id.chromachord.analysis

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

/**
 * Hand edits on a cached report.
 *
 * The sheet works in displayed pitch while the report stores analysis pitch, so
 * most of these tests are about that conversion and about never leaving a hole
 * in the timeline.
 */
class ReportEditTest {

    /** Two chords, C for 4 s then G for 4 s, at analysis pitch. */
    private fun sample(): String = JSONObject(
        """
        {
          "version": 3,
          "audio": { "durationSec": 8.0, "sampleRate": 22050, "channels": 2 },
          "segments": [
            {
              "startSec": 0.0, "endSec": 4.0, "root": 0, "type": "Maj",
              "rawLabel": "C:maj", "typeSource": "exact"
            },
            {
              "startSec": 4.0, "endSec": 8.0, "root": 7, "type": "Maj",
              "bass": 11, "rawLabel": "G:maj/3", "typeSource": "exact"
            }
          ],
          "diagrams": [ { "root": 0, "type": "Maj", "capo": 0, "voicings": [] } ]
        }
        """.trimIndent(),
    ).toString()

    private fun segments(json: String): List<JSONObject> {
        val array = JSONObject(json).getJSONArray("segments")
        return (0 until array.length()).map { array.getJSONObject(it) }
    }

    @Test
    fun `editing stores the analysis pitch, not the displayed one`() {
        // The chart shows everything two semitones up, so the user picks E for
        // a chord the analysis calls D, and B for its bass, which is A.
        val edited = ReportEdit.edit(
            sample(),
            index = 0,
            draft = ChordDraft(root = 4, type = "min7", bass = 11),
            displayOffset = 2,
        )
        val first = segments(edited).first()
        assertEquals(2, first.getInt("root"))
        assertEquals("min7", first.getString("type"))
        assertEquals(9, first.getInt("bass"))
    }

    @Test
    fun `a bass that lands on the root is dropped`() {
        val edited = ReportEdit.edit(
            sample(),
            index = 0,
            draft = ChordDraft(root = 4, type = "Maj", bass = 4),
            displayOffset = 2,
        )
        assertFalse(segments(edited).first().has("bass"))
    }

    @Test
    fun `an edit is marked manual and loses the old raw label`() {
        val edited = ReportEdit.edit(
            sample(),
            index = 1,
            draft = ChordDraft(root = 9, type = "min", bass = null),
            displayOffset = 0,
        )
        val second = segments(edited)[1]
        assertEquals("manual", second.getString("typeSource"))
        assertEquals("manual", second.getString("rawLabel"))
        assertEquals(9, second.getInt("root"))
        assertEquals("min", second.getString("type"))
    }

    @Test
    fun `the no chord draft writes the sentinel shape`() {
        val edited = ReportEdit.edit(
            sample(),
            index = 1,
            draft = ChordDraft(NO_CHORD_ROOT, "N.C.", bass = null),
            displayOffset = -3,
        )
        val second = segments(edited)[1]
        assertEquals(NO_CHORD_ROOT, second.getInt("root"))
        assertEquals("N.C.", second.getString("type"))
        assertFalse(second.has("bass"))
        assertEquals("manual", second.getString("typeSource"))
    }

    @Test
    fun `an unknown chord type is refused`() {
        try {
            ReportEdit.edit(sample(), 0, ChordDraft(0, "ThirteenFlatNine", null), 0)
            fail("an unknown type was accepted")
        } catch (expected: IllegalArgumentException) {
            assertTrue(expected.message!!.contains("ThirteenFlatNine"))
        }
    }

    @Test
    fun `every edit drops stale diagrams`() {
        val edited = ReportEdit.edit(sample(), 0, ChordDraft(2, "Maj", null), 0)
        assertFalse(JSONObject(edited).has("diagrams"))
    }

    @Test
    fun `splitting keeps the timeline contiguous`() {
        val split = ReportEdit.split(sample(), index = 0, atSec = 1.5)!!
        val parts = segments(split)
        assertEquals(3, parts.size)
        assertEquals(0.0, parts[0].getDouble("startSec"), 1e-9)
        assertEquals(1.5, parts[0].getDouble("endSec"), 1e-9)
        assertEquals(1.5, parts[1].getDouble("startSec"), 1e-9)
        assertEquals(4.0, parts[1].getDouble("endSec"), 1e-9)
        assertEquals(4.0, parts[2].getDouble("startSec"), 1e-9)
        // The new half carries the old chord until it is edited.
        assertEquals("Maj", parts[1].getString("type"))
        assertEquals("exact", parts[1].getString("typeSource"))
    }

    @Test
    fun `a cut too close to an edge is refused`() {
        assertNull(ReportEdit.split(sample(), index = 0, atSec = 0.05))
        assertNull(ReportEdit.split(sample(), index = 0, atSec = 3.95))
    }

    @Test
    fun `the split point prefers the playhead but falls back to the middle`() {
        assertEquals(1.5, ReportEdit.splitPoint(0.0, 4.0, 1.5)!!, 1e-9)
        // The playhead sits on the boundary, where a cut is not allowed.
        assertEquals(2.0, ReportEdit.splitPoint(0.0, 4.0, 0.0)!!, 1e-9)
        assertEquals(2.0, ReportEdit.splitPoint(0.0, 4.0, 4.0)!!, 1e-9)
        // A sliver cannot be split at all.
        assertNull(ReportEdit.splitPoint(0.0, 0.15, 0.05))
    }

    @Test
    fun `merging hands the whole span to the previous chord`() {
        val merged = ReportEdit.mergeWithPrevious(sample(), index = 1)!!
        val parts = segments(merged)
        assertEquals(1, parts.size)
        assertEquals(8.0, parts[0].getDouble("endSec"), 1e-9)
        assertEquals(0, parts[0].getInt("root"))
    }

    @Test
    fun `the first segment has nothing to merge into`() {
        assertNull(ReportEdit.mergeWithPrevious(sample(), index = 0))
    }

    @Test
    fun `manual count follows the type source`() {
        assertEquals(0, ReportEdit.manualCount(sample()))
        assertFalse(ReportEdit.isManual(sample(), 0))
        val edited = ReportEdit.edit(sample(), 0, ChordDraft(0, "Maj7", null), 0)
        assertEquals(1, ReportEdit.manualCount(edited))
        assertTrue(ReportEdit.isManual(edited, 0))
        assertFalse(ReportEdit.isManual(edited, 1))
    }
}
