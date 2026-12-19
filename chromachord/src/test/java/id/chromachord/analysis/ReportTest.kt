package id.chromachord.analysis

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * Tests for the JSON contract between `ct-engine` and the UI.
 *
 * The fixture is the report the engine itself produces for the 300 s synthetic
 * progression, so this is a real contract test: if the schema moves, this
 * fails here rather than on a phone.
 */
class ReportTest {

    private val fixture: File by lazy {
        // Unit tests run with the module directory as the working directory.
        File("../chordcore/fixtures/song-300s.json").also {
            assertTrue("fixture missing: ${it.absolutePath}", it.exists())
        }
    }

    private fun fixtureReport(): Report = Report.parse(fixture.readText())

    @Test
    fun `the fixture parses as schema v3`() {
        val json = JSONObject(fixture.readText())
        assertEquals(3, json.getInt("version"))
        // The bar grid is gone: a v3 report is a chord timeline.
        assertTrue(!json.has("rhythm"))
    }

    @Test
    fun `the fixture keeps its timeline`() {
        val report = fixtureReport()
        assertEquals(300.0, report.durationSec, 0.05)
        assertEquals(150, report.segments.size)
    }

    @Test
    fun `segments tile the timeline without gaps`() {
        val segments = fixtureReport().segments
        assertEquals(0.0, segments.first().startSec, 1e-9)
        for (i in 1 until segments.size) {
            assertEquals(
                "segment $i does not start where the previous one ended",
                segments[i - 1].endSec,
                segments[i].startSec,
                1e-9,
            )
        }
        assertTrue(segments.last().endSec >= 299.9)
    }

    @Test
    fun `the progression is the one that was synthesised`() {
        val names = fixtureReport().segments.map { it.displayName }.distinct()
        assertEquals(listOf("C", "G", "Am/C", "F"), names)
    }

    @Test
    fun `every segment carries its own duration`() {
        val segments = fixtureReport().segments
        for (segment in segments) {
            assertTrue("${segment.displayName} has no length", segment.durationSec > 0.0)
            assertEquals(segment.endSec - segment.startSec, segment.durationSec, 1e-12)
        }
        // The fixture changes chord every 2 s, so no chord is a sliver.
        assertEquals(2.0, segments.first().durationSec, 0.1)
    }

    @Test
    fun `a seek just before a chord change still reports the earlier chord`() {
        val report = fixtureReport()
        val second = report.segments[1]

        assertEquals(1, report.segmentIndexAt(second.startSec))
        // A seek is quantised to whole milliseconds, so it can land a hair
        // before the boundary.
        assertEquals(1, report.segmentIndexAt(second.startSec - 0.001))
    }

    @Test
    fun `a seek before the first chord is clamped to the first chord`() {
        val report = fixtureReport()
        assertEquals(0, report.segmentIndexAt(-1.0))
        assertEquals("C", report.segmentAt(-1.0)?.displayName)
    }

    @Test
    fun `a seek past the end is clamped to the last chord`() {
        val report = fixtureReport()
        val last = report.segments.size - 1
        assertEquals(last, report.segmentIndexAt(1_000.0))
        assertEquals(report.segments.last(), report.segmentAt(1_000.0))
    }

    @Test
    fun `an empty report has no current chord`() {
        val report = Report(durationSec = 0.0, segments = emptyList(), diagrams = emptyList())
        assertNull(report.segmentAt(0.0))
        assertEquals(-1, report.segmentIndexAt(0.0))
    }

    @Test
    fun `the preview names the chord count and four chords`() {
        assertEquals("150 chords · C · G · Am/C · F", fixtureReport().preview())
    }

    @Test
    fun `every diagram matches the segment it is for`() {
        val report = fixtureReport()
        assertTrue(report.diagrams.isNotEmpty())
        for (diagram in report.diagrams) {
            val segment = report.segments.firstOrNull { diagram.matches(it) }
            assertNotNull("diagram ${diagram.root}/${diagram.type} has no segment", segment)
            assertEquals(diagram, report.diagramFor(segment!!))
        }
    }

    @Test
    fun `a report without diagrams is still valid`() {
        val json = JSONObject(fixture.readText()).apply { remove("diagrams") }
        val report = Report.parse(json.toString())
        assertTrue(report.diagrams.isEmpty())
        assertNull(report.diagramFor(report.segments.first()))
        assertEquals(150, report.segments.size)
    }

    @Test
    fun `progress runs from zero to one across a segment`() {
        val segment = fixtureReport().segments.first()
        assertEquals(0f, segment.progressAt(segment.startSec - 1.0), 1e-6f)
        assertEquals(0f, segment.progressAt(segment.startSec), 1e-6f)
        assertEquals(0.5f, segment.progressAt((segment.startSec + segment.endSec) / 2), 1e-3f)
        assertEquals(1f, segment.progressAt(segment.endSec), 1e-6f)
        assertEquals(1f, segment.progressAt(segment.endSec + 5.0), 1e-6f)
    }

    @Test
    fun `a zero length segment reads as complete instead of flickering`() {
        val segment = Segment(
            startSec = 2.0,
            endSec = 2.0,
            root = 0,
            type = "Maj",
            bass = null,
            rawLabel = "manual",
            typeSource = "manual",
        )
        assertEquals(1f, segment.progressAt(2.0), 1e-6f)
    }

    @Test
    fun `a v2 report still parses`() {
        // Old cached analyses carry a `rhythm` block the app no longer reads;
        // the segments are unchanged, so a re-analysis is not needed.
        val json = JSONObject(fixture.readText()).apply {
            put("version", 2)
            put("rhythm", JSONObject().put("meter", "4/4").put("bars", org.json.JSONArray()))
        }
        val report = Report.parse(json.toString())
        assertEquals(150, report.segments.size)
        assertEquals("C", report.segmentAt(0.0)?.displayName)
    }
}
