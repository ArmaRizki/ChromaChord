package id.chromachord.analysis

import org.json.JSONArray
import org.json.JSONObject

/** Pitch-class names, sharps only, matching the app's chord labels. */
val ROOT_NAMES = arrayOf("C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B")

/**
 * How far before a bar line a position still counts as that bar, in seconds.
 * Seeks are quantised to whole milliseconds, so a bar line off the millisecond
 * grid can be missed by a fraction of one.
 */
private const val BAR_TOLERANCE = 0.002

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
    /** What the chart shows, e.g. `C`, `Am`, `F#m7`, `C/E`, `N.C.`. */
    val displayName: String
        get() {
            if (root !in 0..11) return "N.C."
            val base = ROOT_NAMES[root] + typeSuffix(type)
            return if (bass != null && bass != root) "$base/${ROOT_NAMES[bass]}" else base
        }
}

data class Bar(
    val index: Int,
    val startSec: Double,
    val endSec: Double,
)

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

/** The schema-v2 report, as much of it as the app shows. */
data class Report(
    val durationSec: Double,
    val meter: String,
    val tempoBpm: Double,
    val barSec: Double,
    val segments: List<Segment>,
    val bars: List<Bar>,
    val diagrams: List<Diagram>,
) {
    /**
     * The bar that contains [seconds].
     *
     * A seek is quantised to whole milliseconds while a bar line is not, so
     * seeking to a bar start can land a fraction of a millisecond *before* the
     * line and report the previous bar. The tolerance absorbs that, and it is
     * smaller than anything a person can see on the playhead.
     */
    fun barAt(seconds: Double): Bar? =
        bars.lastOrNull { it.startSec <= seconds + BAR_TOLERANCE } ?: bars.firstOrNull()

    fun diagramFor(segment: Segment): Diagram? =
        diagrams.firstOrNull { it.matches(segment) }

    /** A one-line summary for the library row. */
    fun preview(): String {
        val chords = segments
            .map { it.displayName }
            .filter { it != "N.C." }
            .distinct()
            .take(4)
            .joinToString(" · ")
        val tempo = "%.0f BPM".format(tempoBpm)
        return listOf(meter, tempo, chords).filter { it.isNotBlank() }.joinToString(" · ")
    }

    companion object {
        fun parse(json: String): Report {
            val root = JSONObject(json)
            val audio = root.getJSONObject("audio")
            val rhythm = root.getJSONObject("rhythm")

            val segments = root.getJSONArray("segments").map { parseSegment(it) }
            val bars = rhythm.getJSONArray("bars").map { element ->
                Bar(
                    index = element.getInt("index"),
                    startSec = element.getDouble("startSec"),
                    endSec = element.getDouble("endSec"),
                )
            }
            val diagrams = if (root.has("diagrams")) {
                root.getJSONArray("diagrams").map { parseDiagram(it) }
            } else {
                emptyList()
            }

            return Report(
                durationSec = audio.optDouble("durationSec", 0.0),
                meter = rhythm.optString("meter", "4/4"),
                tempoBpm = rhythm.optDouble("tempoBpm", 0.0),
                barSec = rhythm.optDouble("barSeconds", 2.0),
                segments = segments,
                bars = bars,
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

/** One chord as it appears inside one bar, clipped to that bar. */
data class BarChordView(
    val segment: Segment,
    val startSec: Double,
    val endSec: Double,
    val share: Float,
)

/**
 * Chords per bar, rebuilt from the segments.
 *
 * The rhythm stage stores raw dictionary labels in its bars; the chart needs
 * the transposed root and type, so it intersects the arranged segments with
 * each bar instead.
 *
 * Segments and bars come from one grid, so a change on a bar line belongs to
 * exactly one of the two bars. The epsilon guards the boundary anyway: a
 * floating-point hair of a chord is not something to draw.
 */
fun Report.barChords(): List<List<BarChordView>> {
    val epsilon = 1e-6
    var cursor = 0
    return bars.map { bar ->
        while (cursor < segments.size && segments[cursor].endSec <= bar.startSec + epsilon) cursor++
        val span = (bar.endSec - bar.startSec).coerceAtLeast(1e-9)
        val chords = mutableListOf<BarChordView>()
        var index = cursor
        while (index < segments.size && segments[index].startSec < bar.endSec - epsilon) {
            val segment = segments[index]
            val from = maxOf(segment.startSec, bar.startSec)
            val to = minOf(segment.endSec, bar.endSec)
            if (to - from > epsilon) {
                chords += BarChordView(segment, from, to, ((to - from) / span).toFloat())
            }
            index++
        }
        chords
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
