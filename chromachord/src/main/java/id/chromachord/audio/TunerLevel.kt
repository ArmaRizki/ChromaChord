package id.chromachord.audio

import kotlin.math.ceil
import kotlin.math.log10
import kotlin.math.sqrt

/** One microphone frame: the detected note, if any, and the input level. */
data class TunerFrame(
    val reading: NoteReading?,
    /** Smoothed microphone input level in dBFS, between [TunerLevel.FLOOR_DB] and [TunerLevel.CEILING_DB]. */
    val levelDb: Double,
)

/**
 * Microphone input level measurement for the tuner meter.
 *
 * The level is independent of pitch detection: it is derived from the RMS of
 * the same PCM window, so the meter moves for noise and quiet signals too.
 * Values are in dBFS relative to 16-bit full scale, with a −60 dB floor.
 */
object TunerLevel {
    const val FLOOR_DB = -60.0
    const val CEILING_DB = 0.0
    const val SEGMENT_COUNT = 20

    /** Slow release: at most 1.5 dB per ~46 ms frame, so the meter does not flicker. */
    const val RELEASE_DB_PER_FRAME = 1.5

    /** Fast attack: close most of the gap to a louder signal in a single frame. */
    private const val ATTACK_FACTOR = 0.65

    /**
     * Mean-subtracted RMS of [pcm] (PCM16) converted to dBFS.
     *
     * DC offset is removed before squaring, so a biased microphone does not
     * register as signal. Silence, an empty buffer, or anything at or below
     * [FLOOR_DB] returns [FLOOR_DB].
     */
    fun levelDb(pcm: ShortArray, length: Int = pcm.size): Double {
        val count = minOf(length, pcm.size).coerceAtLeast(0)
        if (count == 0) return FLOOR_DB

        var sum = 0.0
        for (i in 0 until count) sum += pcm[i].toDouble()
        val mean = sum / count

        var energy = 0.0
        for (i in 0 until count) {
            val normalized = (pcm[i].toDouble() - mean) / 32768.0
            energy += normalized * normalized
        }
        val rms = sqrt(energy / count)
        if (!rms.isFinite() || rms <= 0.0) return FLOOR_DB

        val db = 20.0 * log10(rms)
        if (!db.isFinite()) return FLOOR_DB
        return db.coerceIn(FLOOR_DB, CEILING_DB)
    }

    /**
     * Smoothes consecutive measured levels with a fast attack and a slow
     * release. A louder reading is approached by [ATTACK_FACTOR]; a quieter
     * one falls by at most [RELEASE_DB_PER_FRAME].
     */
    fun smoothLevel(previousDb: Double, measuredDb: Double): Double {
        val target = if (measuredDb.isFinite()) {
            measuredDb.coerceIn(FLOOR_DB, CEILING_DB)
        } else {
            FLOOR_DB
        }
        if (!previousDb.isFinite()) return target
        val previous = previousDb.coerceIn(FLOOR_DB, CEILING_DB)
        return if (target >= previous) {
            previous + (target - previous) * ATTACK_FACTOR
        } else {
            maxOf(target, previous - RELEASE_DB_PER_FRAME)
        }
    }

    /** Maps a dBFS level onto 0..[segments] meter segments. */
    fun segmentCount(levelDb: Double?, segments: Int = SEGMENT_COUNT): Int {
        if (levelDb == null || !levelDb.isFinite() || segments <= 0) return 0
        if (levelDb <= FLOOR_DB) return 0
        if (levelDb >= CEILING_DB) return segments
        val fraction = (levelDb - FLOOR_DB) / (CEILING_DB - FLOOR_DB)
        return ceil(fraction * segments).toInt().coerceIn(0, segments)
    }
}
