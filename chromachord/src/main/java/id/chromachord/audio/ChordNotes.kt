package id.chromachord.audio

import id.chromachord.analysis.Report
import id.chromachord.analysis.Segment

/** One note of a preview strum, with its offset from the first string. */
data class ChordNote(val midi: Int, val delayMs: Int)

/**
 * Turns the chord the chart is showing into strings a guitar would sound.
 *
 * The first choice is the diagram the engine already drew: its frets plus the
 * capo give the exact sounding pitches, including slash basses. A chord with
 * no diagram falls back to the quality's intervals from the taxonomy.
 */
object ChordNotes {
    /** MIDI numbers of standard tuning, low to high. */
    private val OPEN_MIDI = intArrayOf(40, 45, 50, 55, 59, 64)

    private const val STRUM_STEP_MS = 22

    private val INTERVALS: Map<String, IntArray> = mapOf(
        "Maj" to intArrayOf(0, 4, 7),
        "min" to intArrayOf(0, 3, 7),
        "7" to intArrayOf(0, 4, 7, 10),
        "Maj7" to intArrayOf(0, 4, 7, 11),
        "min7" to intArrayOf(0, 3, 7, 10),
        "dim" to intArrayOf(0, 3, 6),
        "dim7" to intArrayOf(0, 3, 6, 9),
        "aug" to intArrayOf(0, 4, 8),
        "sus4" to intArrayOf(0, 5, 7),
        "1+2+5" to intArrayOf(0, 2, 7),
        "1+5" to intArrayOf(0, 7),
        "1+8" to intArrayOf(0, 12),
        "min7b5" to intArrayOf(0, 3, 6, 10),
        "Maj6" to intArrayOf(0, 4, 7, 9),
        "min6" to intArrayOf(0, 3, 7, 9),
        "Maj9" to intArrayOf(0, 4, 7, 11, 14),
        "min9" to intArrayOf(0, 3, 7, 10, 14),
        "7/13" to intArrayOf(0, 4, 7, 10, 21),
        "7/9" to intArrayOf(0, 4, 7, 10, 14),
        "11" to intArrayOf(0, 2, 4, 5, 7, 10),
        "13" to intArrayOf(0, 2, 4, 5, 7, 9, 10),
        "Maj7#11" to intArrayOf(0, 4, 7, 11, 18),
        "min11" to intArrayOf(0, 3, 7, 10, 14, 17),
        "minAdd9" to intArrayOf(0, 3, 7, 14),
        "MajAdd9" to intArrayOf(0, 4, 7, 14),
        "minMaj7" to intArrayOf(0, 3, 7, 11),
        "minMaj9" to intArrayOf(0, 3, 7, 11, 14),
        "6/9" to intArrayOf(0, 4, 7, 9, 14),
        "7sus4" to intArrayOf(0, 5, 7, 10),
        "7b5" to intArrayOf(0, 4, 6, 10),
        "7#11" to intArrayOf(0, 4, 7, 10, 18),
        "7b9" to intArrayOf(0, 4, 7, 10, 13),
        "7b13" to intArrayOf(0, 4, 7, 10, 20),
        "7#9" to intArrayOf(0, 4, 7, 10, 15),
        "Maj7aug" to intArrayOf(0, 4, 8, 11),
        "7aug" to intArrayOf(0, 4, 8, 10),
    )

    fun forSegment(segment: Segment, report: Report): List<ChordNote> {
        if (segment.isNoChord) return emptyList()

        val diagram = report.diagramFor(segment)
        val voicing = diagram?.voicings?.firstOrNull()
        if (diagram != null && voicing != null) {
            val notes = voicing.frets.indices.mapNotNull { string ->
                val fret = voicing.frets[string]
                if (fret < 0) {
                    null
                } else {
                    ChordNote(OPEN_MIDI[string] + diagram.capo + fret, 0)
                }
            }
            if (notes.isNotEmpty()) {
                return notes.mapIndexed { index, note ->
                    note.copy(delayMs = index * STRUM_STEP_MS)
                }
            }
        }

        val root = 48 + segment.root
        val intervals = INTERVALS[segment.type] ?: intArrayOf(0, 4, 7)
        val notes = intervals
            .map { ChordNote(root + it, 0) }
            .toMutableList()
        val bass = segment.bass
        if (bass != null && bass != segment.root) {
            notes += ChordNote(36 + bass, 0)
        }
        return notes
            .distinctBy { it.midi }
            .sortedBy { it.midi }
            .mapIndexed { index, note -> note.copy(delayMs = index * STRUM_STEP_MS) }
    }
}
