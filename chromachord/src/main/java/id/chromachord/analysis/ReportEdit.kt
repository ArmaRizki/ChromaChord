package id.chromachord.analysis

import org.json.JSONArray
import org.json.JSONObject

/** Root value of the no-chord sentinel, as the schema defines it. */
const val NO_CHORD_ROOT = 127

/**
 * The shortest segment a split may create, in seconds.
 *
 * Ten frames of the analyser are 0.232 s, so 0.1 s is already finer than the
 * model's own resolution. Below that a block is impossible to see or to tap.
 */
const val MIN_EDIT_SEGMENT_SEC = 0.1

/**
 * What the edit sheet chose, written in the pitch the user sees on screen.
 *
 * A transpose or capo moves every name, so the caller converts this back to the
 * analysis pitch before it is stored; see [ReportEdit.edit]'s `displayOffset`.
 */
data class ChordDraft(
    val root: Int,
    val type: String,
    val bass: Int?,
) {
    val isNoChord: Boolean get() = root == NO_CHORD_ROOT
}

/**
 * Hand edits on top of a cached report, as pure JSON transformations.
 *
 * The engine's report is the source of truth for the chart; the app edits it
 * and lets `ct-arrange` rebuild the diagrams, so hand moves and the transpose
 * controls stay consistent. The functions below return report JSON **without**
 * its `diagrams` array: the caller regenerates them with `Engine.arrange` before
 * saving, and a stale diagram would otherwise win on screen because diagrams
 * are matched by root, type and bass.
 */
object ReportEdit {

    /** How many segments were set by hand. */
    fun manualCount(reportJson: String): Int {
        val segments = JSONObject(reportJson).getJSONArray("segments")
        return (0 until segments.length()).count {
            segments.getJSONObject(it).optString("typeSource") == "manual"
        }
    }

    fun isManual(reportJson: String, index: Int): Boolean {
        val segments = JSONObject(reportJson).getJSONArray("segments")
        if (index !in 0 until segments.length()) return false
        return segments.getJSONObject(index).optString("typeSource") == "manual"
    }

    /**
     * Replace one segment's chord.
     *
     * [displayOffset] is `transpose - capo`: the draft is in displayed pitch, so
     * the stored root is the displayed root minus that offset. The type itself
     * does not transpose.
     */
    fun edit(reportJson: String, index: Int, draft: ChordDraft, displayOffset: Int): String {
        require(!draft.isNoChord || draft.type == "N.C.") {
            "a no-chord draft must use the N.C. label"
        }
        require(draft.isNoChord || draft.type in ALL_CHORD_TYPES) {
            "unknown chord type ${draft.type}"
        }

        val report = JSONObject(reportJson)
        val segments = report.getJSONArray("segments")
        require(index in 0 until segments.length()) { "segment $index is out of range" }
        val segment = segments.getJSONObject(index)

        if (draft.isNoChord) {
            segment.put("root", NO_CHORD_ROOT)
            segment.put("type", "N.C.")
            segment.remove("bass")
        } else {
            val root = wrap(draft.root - displayOffset)
            segment.put("root", root)
            segment.put("type", draft.type)
            val bass = draft.bass
                ?.let { wrap(it - displayOffset) }
                ?.takeIf { it != root }
            if (bass == null) segment.remove("bass") else segment.put("bass", bass)
        }

        // The dictionary said nothing about this chord any more, and the old
        // label would be a false audit trail for a hand-set chord.
        segment.put("rawLabel", "manual")
        segment.put("typeSource", "manual")
        report.remove("diagrams")
        return report.toString()
    }

    /**
     * Cut the segment at [atSec] and insert an empty-handed copy after it.
     *
     * Returns `null` when the cut would leave either side shorter than
     * [MIN_EDIT_SEGMENT_SEC]. The new segment keeps the old chord, so the caller
     * can open its editor without the chart ever showing a hole.
     */
    fun split(reportJson: String, index: Int, atSec: Double): String? {
        val report = JSONObject(reportJson)
        val segments = report.getJSONArray("segments")
        if (index !in 0 until segments.length()) return null
        val segment = segments.getJSONObject(index)
        val start = segment.getDouble("startSec")
        val end = segment.getDouble("endSec")
        if (atSec - start < MIN_EDIT_SEGMENT_SEC) return null
        if (end - atSec < MIN_EDIT_SEGMENT_SEC) return null

        val right = JSONObject(segment.toString())
        right.put("startSec", atSec)
        segment.put("endSec", atSec)

        val out = JSONArray()
        for (i in 0 until segments.length()) {
            out.put(segments.getJSONObject(i))
            if (i == index) out.put(right)
        }
        report.put("segments", out)
        report.remove("diagrams")
        return report.toString()
    }

    /**
     * Merge the segment at [index] into the one before it.
     *
     * The first segment has nothing to merge into, so it returns `null`.
     */
    fun mergeWithPrevious(reportJson: String, index: Int): String? {
        if (index <= 0) return null
        val report = JSONObject(reportJson)
        val segments = report.getJSONArray("segments")
        if (index >= segments.length()) return null

        val previous = segments.getJSONObject(index - 1)
        val current = segments.getJSONObject(index)
        previous.put("endSec", current.getDouble("endSec"))

        val out = JSONArray()
        for (i in 0 until segments.length()) {
            if (i != index) out.put(segments.getJSONObject(i))
        }
        report.put("segments", out)
        report.remove("diagrams")
        return report.toString()
    }

    /**
     * Where a split lands for the button in the sheet.
     *
     * The playhead is used when it is far enough from both edges; otherwise the
     * middle, so adding a chord never needs an exact position. `null` means the
     * segment itself is too short to split at all.
     */
    fun splitPoint(startSec: Double, endSec: Double, playhead: Double): Double? {
        if (endSec - startSec < 2 * MIN_EDIT_SEGMENT_SEC) return null
        val inside = playhead - startSec >= MIN_EDIT_SEGMENT_SEC &&
            endSec - playhead >= MIN_EDIT_SEGMENT_SEC
        return if (inside) playhead else (startSec + endSec) / 2
    }

    private fun wrap(pitch: Int): Int = ((pitch % 12) + 12) % 12
}
