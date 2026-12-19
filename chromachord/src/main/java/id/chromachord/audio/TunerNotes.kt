package id.chromachord.audio

import kotlin.math.abs
import kotlin.math.log2
import kotlin.math.pow
import kotlin.math.roundToInt

/**
 * The two tuning modes the app offers.
 *
 * The mode only changes the frequency window the detector searches. Guitar
 * skips the very low and very high ends so hum and hiss have less chance of
 * turning into a reading; the notes themselves still use standard chromatic
 * naming.
 */
enum class TunerInstrument(val minFrequencyHz: Double, val maxFrequencyHz: Double) {
    CHROMATIC(55.0, 1760.0),
    GUITAR(60.0, 1400.0),
}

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
 * Equal-tempered note mapping around A4 = 440 Hz.
 *
 * Note names are data, not UI text, like the chord names in the chart. Sharp
 * names are used for every accidental; the tuner does not choose flats.
 */
object TunerNotes {
    const val REFERENCE_HZ = 440.0
    const val REFERENCE_MIDI = 69
    const val IN_TUNE_CENTS = 5.0

    private val NAMES = arrayOf(
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    )

    fun fromPitch(reading: PitchReading): NoteReading {
        val exactMidi = REFERENCE_MIDI + 12.0 * log2(reading.frequencyHz / REFERENCE_HZ)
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

    fun frequencyForMidi(midi: Int): Double =
        REFERENCE_HZ * 2.0.pow((midi - REFERENCE_MIDI) / 12.0)
}
