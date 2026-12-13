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
    fun `the fixture parses as schema v2`() {
        val json = JSONObject(fixture.readText())
        assertEquals(2, json.getInt("version"))
    }

    @Test
    fun `the fixture keeps its timeline`() {
        val report = fixtureReport()
        assertEquals(300.0, report.durationSec, 0.05)
        assertEquals("4/4", report.meter)
        assertEquals(120.0, report.tempoBpm, 0.5)
        assertEquals(150, report.segments.size)
        assertEquals(150, report.bars.size)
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
    fun `bars tile the timeline without gaps`() {
        val bars = fixtureReport().bars
        assertEquals(0, bars.first().index)
        for (i in 1 until bars.size) {
            assertEquals(bars[i - 1].endSec, bars[i].startSec, 1e-9)
        }
    }

    @Test
    fun `the progression is the one that was synthesised`() {
        val names = fixtureReport().segments.map { it.displayName }.distinct()
        assertEquals(listOf("C", "G", "Am/C", "F"), names)
    }

    @Test
    fun `a chord on a bar line belongs to exactly one bar`() {
        val report = fixtureReport()
        val views = report.barChords()

        assertEquals(report.bars.size, views.size)
        for ((index, chords) in views.withIndex()) {
            val bar = report.bars[index]
            var covered = 0.0
            for (chord in chords) {
                assertTrue(
                    "bar $index chord starts before the bar",
                    chord.startSec >= bar.startSec - 1e-6,
                )
                assertTrue(
                    "bar $index chord ends after the bar",
                    chord.endSec <= bar.endSec + 1e-6,
                )
                covered += chord.share
            }
            assertEquals("bar $index shares do not add up", 1.0, covered, 1e-4)
        }
    }

    @Test
    fun `one chord per bar covers the whole bar`() {
        // The 300 s fixture changes chord every 2 s, which is one bar at
        // 120 BPM in 4/4.
        val first = fixtureReport().barChords().first()
        assertEquals(1, first.size)
        assertEquals(1.0, first[0].share.toDouble(), 1e-4)
    }

    @Test
    fun `two chords per bar split it evenly`() {
        // Half-bar changes, as in the `song-halfbar` fixture.
        val report = Report(
            durationSec = 1.0,
            meter = "4/4",
            tempoBpm = 120.0,
            barSec = 1.0,
            segments = listOf(
                Segment(0.0, 0.5, root = 0, type = "Maj", bass = null, rawLabel = "", typeSource = "exact"),
                Segment(0.5, 1.0, root = 7, type = "Maj", bass = null, rawLabel = "", typeSource = "exact"),
            ),
            bars = listOf(Bar(0, 0.0, 1.0)),
            diagrams = emptyList(),
        )

        val chords = report.barChords().single()
        assertEquals(2, chords.size)
        assertEquals(0.5, chords[0].share.toDouble(), 1e-4)
        assertEquals(0.5, chords[1].share.toDouble(), 1e-4)
        assertEquals("C", chords[0].segment.displayName)
        assertEquals("G", chords[1].segment.displayName)
    }

    @Test
    fun `a seek just before a bar line still reports that bar`() {
        val report = fixtureReport()
        val second = report.bars[1]

        assertEquals(1, report.barAt(second.startSec)?.index ?: -1)
        // A seek is quantised to whole milliseconds, so it can land a hair
        // before the line.
        assertEquals(1, report.barAt(second.startSec - 0.001)?.index ?: -1)
    }

    @Test
    fun `a seek before the first bar is clamped to the first bar`() {
        val report = fixtureReport()
        assertEquals(0, report.barAt(-1.0)?.index ?: -1)
    }

    @Test
    fun `a seek past the end is clamped to the last bar`() {
        val report = fixtureReport()
        assertEquals(report.bars.last().index, report.barAt(1_000.0)?.index ?: -1)
    }

    @Test
    fun `the preview names the meter, the tempo and four chords`() {
        assertEquals("4/4 · 120 BPM · C · G · Am/C · F", fixtureReport().preview())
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
}
