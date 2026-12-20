package id.chromachord.audio

import kotlin.math.abs
import kotlin.math.log2
import kotlin.math.pow
import kotlin.math.roundToInt

/** A pitch converted to the nearest equal-tempered note. */
data class NoteReading(
    val frequencyHz: Double,
    val confidence: Double,
    val midi: Int,
    val noteName: String,
    val octave: Int,
    /** Offset from the nearest note in cents, in −50..+50. */
    val cents: Double,
) {
    val inTune: Boolean get() = abs(cents) <= TunerNotes.IN_TUNE_CENTS

    /** Flat: the pitch has to come up to reach the nearest note. */
    val needsTuneUp: Boolean get() = cents < -TunerNotes.IN_TUNE_CENTS

    /** Sharp: the pitch has to come down to reach the nearest note. */
    val needsTuneDown: Boolean get() = cents > TunerNotes.IN_TUNE_CENTS
}

/**
 * Chromatic equal-tempered note mapping around a configurable A4 reference
 * (440 Hz by default).
 *
 * Note names are data, not UI text, like the chord names in the chart. Sharp
 * names are used for every accidental; the tuner does not choose flats.
 */
object TunerNotes {
    const val DEFAULT_REFERENCE_HZ = 440.0
    const val MIN_REFERENCE_HZ = 400.0
    const val MAX_REFERENCE_HZ = 480.0
    const val MIN_FREQUENCY_HZ = 55.0
    const val MAX_FREQUENCY_HZ = 1760.0
    const val REFERENCE_MIDI = 69
    const val IN_TUNE_CENTS = 5.0

    private val NAMES = arrayOf(
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    )

    /** Clamps an A4 reference to the supported range and rejects NaN/infinity. */
    fun sanitizeReferenceHz(referenceHz: Double): Double =
        if (referenceHz.isFinite()) {
            referenceHz.coerceIn(MIN_REFERENCE_HZ, MAX_REFERENCE_HZ)
        } else {
            DEFAULT_REFERENCE_HZ
        }

    fun fromPitch(
        reading: PitchReading,
        referenceHz: Double = DEFAULT_REFERENCE_HZ,
    ): NoteReading {
        val reference = sanitizeReferenceHz(referenceHz)
        val exactMidi = REFERENCE_MIDI + 12.0 * log2(reading.frequencyHz / reference)
        val nearest = exactMidi.roundToInt()
        val cents = (exactMidi - nearest) * 100.0
        val name = NAMES[Math.floorMod(nearest, 12)]
        val octave = Math.floorDiv(nearest, 12) - 1
        return NoteReading(
            frequencyHz = reading.frequencyHz,
            confidence = reading.confidence,
            midi = nearest,
            noteName = name,
            octave = octave,
            cents = cents,
        )
    }

    fun frequencyForMidi(
        midi: Int,
        referenceHz: Double = DEFAULT_REFERENCE_HZ,
    ): Double = sanitizeReferenceHz(referenceHz) * 2.0.pow((midi - REFERENCE_MIDI) / 12.0)
}
