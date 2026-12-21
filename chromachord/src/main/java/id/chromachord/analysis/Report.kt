package id.chromachord.analysis

import org.json.JSONArray
import org.json.JSONObject

/** Pitch-class names, sharps only, matching the app's chord labels. */
val ROOT_NAMES = arrayOf("C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B")

/** What the chart calls a segment with no chord. */
const val NO_CHORD_NAME = "No chord"

/**
 * How far before a segment boundary a position still counts as that segment,
 * in seconds. Seeks are quantised to whole milliseconds, so a boundary off the
 * millisecond grid can be missed by a fraction of one.
 */
private const val SEEK_TOLERANCE = 0.002

/** One chord over a time range, already transposed and simplified. */
data class Segment(
    val startSec: Double,
    val endSec: Double,
    val root: Int,
    val type: String,
    val bass: Int?,
    val rawLabel: String,
    val typeSource: String,
) {
    /** True when the analysis found no pitched chord here. */
    val isNoChord: Boolean get() = root !in 0..11

    /** What the chart shows, e.g. `C`, `Am`, `F#m7`, `C/E`, `No chord`. */
    val displayName: String
        get() {
            if (isNoChord) return NO_CHORD_NAME
            val base = ROOT_NAMES[root] + typeSuffix(type)
            return if (bass != null && bass != root) "$base/${ROOT_NAMES[bass]}" else base
        }

    /** How long this chord sounds, in seconds. */
    val durationSec: Double get() = (endSec - startSec).coerceAtLeast(0.0)

    /**
     * How much of this chord has played at [seconds], from 0 to 1.
     *
     * A segment is a closed range for drawing purposes: before it starts the
     * fill is empty, at or past its end it is full. The caller clamps instead of
     * hiding, so a zero-length segment reads as complete rather than as a
     * flicker at zero.
     */
    fun progressAt(seconds: Double): Float {
        val span = endSec - startSec
        if (span <= 0.0) return 1f
        return ((seconds - startSec) / span).coerceIn(0.0, 1.0).toFloat()
    }
}

data class Voicing(
    val frets: IntArray,
    val minFret: Int,
    val maxFret: Int,
    val fingers: Int,
    val barre: Int?,
    val cost: Double,
)

data class Diagram(
    val root: Int,
    val type: String,
    val bass: Int?,
    val capo: Int,
    val voicings: List<Voicing>,
) {
    fun matches(segment: Segment): Boolean =
        segment.root == root && segment.type == type && segment.bass == bass
}

/** The schema-v3 report, as much of it as the app shows. */
data class Report(
    val durationSec: Double,
    val segments: List<Segment>,
    val diagrams: List<Diagram>,
) {
    /**
     * The segment that sounds at [seconds].
     *
     * A seek is quantised to whole milliseconds while a segment boundary is
     * not, so seeking to a chord start can land a fraction of a millisecond
     * *before* the boundary and report the previous chord. The tolerance
     * absorbs that, and it is smaller than anything a person can see on the
     * playhead.
     */
    fun segmentAt(seconds: Double): Segment? {
        val index = segmentIndexAt(seconds)
        return if (index >= 0) segments[index] else null
    }

    /** The index of the segment that sounds at [seconds], 0-based; -1 if none. */
    fun segmentIndexAt(seconds: Double): Int {
        if (segments.isEmpty()) return -1
        val probe = seconds + SEEK_TOLERANCE
        var low = 0
        var high = segments.size - 1
        var found = -1
        while (low <= high) {
            val mid = (low + high) / 2
            if (segments[mid].startSec <= probe) {
                found = mid
                low = mid + 1
            } else {
                high = mid - 1
            }
        }
        return if (found >= 0) found else 0
    }

    fun diagramFor(segment: Segment): Diagram? =
        diagrams.firstOrNull { it.matches(segment) }

    /** A one-line summary for the library row. */
    fun preview(): String {
        val chords = segments
            .filter { !it.isNoChord }
            .map { it.displayName }
            .distinct()
            .take(4)
            .joinToString(" · ")
        val count = segments.count { !it.isNoChord }
        val noun = if (count == 1) "chord" else "chords"
        return listOf("$count $noun", chords).filter { it.isNotBlank() }.joinToString(" · ")
    }

    companion object {
        fun parse(json: String): Report {
            val root = JSONObject(json)
            val audio = root.getJSONObject("audio")

            val segments = root.getJSONArray("segments").map { parseSegment(it) }
            val diagrams = if (root.has("diagrams")) {
                root.getJSONArray("diagrams").map { parseDiagram(it) }
            } else {
                emptyList()
            }

            return Report(
                durationSec = audio.optDouble("durationSec", 0.0),
                segments = segments,
                diagrams = diagrams,
            )
        }

        private fun parseSegment(json: JSONObject): Segment = Segment(
            startSec = json.getDouble("startSec"),
            endSec = json.getDouble("endSec"),
            root = json.getInt("root"),
            type = json.getString("type"),
            bass = if (json.has("bass") && !json.isNull("bass")) json.getInt("bass") else null,
            rawLabel = json.optString("rawLabel", ""),
            typeSource = json.optString("typeSource", "exact"),
        )

        private fun parseDiagram(json: JSONObject): Diagram = Diagram(
            root = json.getInt("root"),
            type = json.getString("type"),
            bass = if (json.has("bass") && !json.isNull("bass")) json.getInt("bass") else null,
            capo = json.optInt("capo", 0),
            voicings = json.getJSONArray("voicings").map { element ->
                Voicing(
                    frets = element.getJSONArray("frets").let { frets ->
                        IntArray(frets.length()) { frets.getInt(it) }
                    },
                    minFret = element.optInt("minFret", 0),
                    maxFret = element.optInt("maxFret", 0),
                    fingers = element.optInt("fingers", 0),
                    barre = if (element.has("barre") && !element.isNull("barre")) {
                        element.getInt("barre")
                    } else {
                        null
                    },
                    cost = element.optDouble("cost", 0.0),
                )
            },
        )

        private fun <T> JSONArray.map(transform: (JSONObject) -> T): List<T> =
            List(length()) { index -> transform(getJSONObject(index)) }
    }
}

fun typeSuffix(type: String): String = when (type) {
    "Maj" -> ""
    "min" -> "m"
    "7" -> "7"
    "Maj7" -> "maj7"
    "min7" -> "m7"
    "dim" -> "dim"
    "dim7" -> "dim7"
    "aug" -> "aug"
    "sus4" -> "sus4"
    "1+2+5" -> "(1+2+5)"
    "1+5" -> "5"
    "1+8" -> "8"
    "min7b5" -> "m7b5"
    "Maj6" -> "6"
    "min6" -> "m6"
    "Maj9" -> "maj9"
    "min9" -> "m9"
    "7/13" -> "7/13"
    "7/9" -> "7/9"
    "11" -> "11"
    "13" -> "13"
    "Maj7#11" -> "maj7#11"
    "min11" -> "m11"
    "minAdd9" -> "m(add9)"
    "MajAdd9" -> "add9"
    "minMaj7" -> "mMaj7"
    "minMaj9" -> "mMaj9"
    "6/9" -> "6/9"
    "7sus4" -> "7sus4"
    "7b5" -> "7b5"
    "7#11" -> "7#11"
    "7b9" -> "7b9"
    "7b13" -> "7b13"
    "7#9" -> "7#9"
    "Maj7aug" -> "maj7#5"
    "7aug" -> "7#5"
    "N.C." -> ""
    else -> type
}

/**
 * Every chord type the engine can write, in the engine's preference order.
 *
 * This mirrors `ChordType::ALL` in `ct-taxonomy`; `NamingTest` pins the order so
 * a type added on the Rust side cannot quietly disappear from the picker.
 */
val ALL_CHORD_TYPES: List<String> = listOf(
    "Maj", "min", "7", "Maj7", "min7", "dim", "dim7", "aug", "sus4",
    "1+2+5", "1+5", "1+8", "min7b5", "Maj6", "min6", "Maj9", "min9",
    "7/13", "7/9", "11", "13", "Maj7#11", "min11", "minAdd9", "MajAdd9",
    "minMaj7", "minMaj9", "6/9", "7sus4", "7b5", "7#11", "7b9", "7b13",
    "7#9", "Maj7aug", "7aug",
)
