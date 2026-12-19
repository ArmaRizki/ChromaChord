package id.chromachord.audio

import java.util.Random
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.log2
import kotlin.math.roundToInt
import kotlin.math.sin
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class PitchDetectorTest {
    private val detector = PitchDetector()

    private fun centsBetween(actual: Double, expected: Double): Double =
        1200.0 * log2(actual / expected)

    private fun tone(
        frequencyHz: Double,
        amplitude: Double = 0.4,
        samples: Int = PitchDetector.ANALYSIS_SAMPLES,
        harmonics: List<Pair<Int, Double>> = listOf(1 to 1.0),
    ): ShortArray {
        val out = ShortArray(samples)
        val totalGain = harmonics.sumOf { it.second }
        for (i in 0 until samples) {
            val t = i.toDouble() / PitchDetector.SAMPLE_RATE_HZ
            var value = 0.0
            for ((multiple, gain) in harmonics) {
                value += gain * sin(2.0 * PI * frequencyHz * multiple * t)
            }
            val normalized = value / totalGain * amplitude
            out[i] = (normalized * Short.MAX_VALUE)
                .roundToInt()
                .coerceIn(Short.MIN_VALUE.toInt(), Short.MAX_VALUE.toInt())
                .toShort()
        }
        return out
    }

    private fun detect(frequencyHz: Double, instrument: TunerInstrument = TunerInstrument.CHROMATIC): NoteReading? {
        val pitch = detector.detect(
            tone(frequencyHz),
            instrument.minFrequencyHz,
            instrument.maxFrequencyHz,
        ) ?: return null
        return TunerNotes.fromPitch(pitch)
    }

    @Test
    fun openGuitarStringsAreDetectedAccurately() {
        val strings = listOf(
            Triple("E", 2, 82.4069),
            Triple("A", 2, 110.0),
            Triple("D", 3, 146.8324),
            Triple("G", 3, 195.9977),
            Triple("B", 3, 246.9417),
            Triple("E", 4, 329.6276),
        )
        for ((name, octave, expectedHz) in strings) {
            val note = detect(expectedHz, TunerInstrument.GUITAR)
            assertNotNull("$name$octave was not detected", note)
            note!!
            assertTrue(
                "$name$octave detected ${note.frequencyHz} Hz, ${abs(note.cents)} cents off",
                abs(note.cents) <= 5.0,
            )
            assertTrue("$name$octave mapped to ${note.noteName}${note.octave}", note.noteName == name && note.octave == octave)
        }
    }

    @Test
    fun a4IsDetectedWithinTwoCents() {
        val pitch = detector.detect(
            tone(440.0),
            TunerInstrument.CHROMATIC.minFrequencyHz,
            TunerInstrument.CHROMATIC.maxFrequencyHz,
        )
        assertNotNull(pitch)
        assertTrue(abs(centsBetween(pitch!!.frequencyHz, 440.0)) <= 2.0)
        assertTrue(pitch.confidence > 0.9)
    }

    @Test
    fun detunedA4ReportsSignedCents() {
        val expectedCents = 17.0
        val frequency = 440.0 * Math.pow(2.0, expectedCents / 1200.0)
        val note = detect(frequency)!!
        assertTrue(note.noteName == "A" && note.octave == 4)
        assertTrue(
            "expected ~+17 cents, got ${note.cents}",
            abs(note.cents - expectedCents) <= 4.0,
        )
        assertTrue(note.needsTuneDown)
    }

    @Test
    fun harmonicRichNoteKeepsItsFundamental() {
        val expectedHz = 196.0
        val pitch = detector.detect(
            tone(expectedHz, harmonics = listOf(1 to 1.0, 2 to 0.5, 3 to 0.25, 4 to 0.15)),
            TunerInstrument.GUITAR.minFrequencyHz,
            TunerInstrument.GUITAR.maxFrequencyHz,
        )
        assertNotNull(pitch)
        val note = TunerNotes.fromPitch(pitch!!)
        assertTrue("fundamental slipped to ${note.noteName}${note.octave}", note.noteName == "G" && note.octave == 3)
        assertTrue(abs(centsBetween(pitch.frequencyHz, expectedHz)) <= 5.0)
    }

    @Test
    fun chromaticRangeCoversLowAndHighNotes() {
        val low = detect(55.0, TunerInstrument.CHROMATIC)
        assertNotNull("A1 was not detected", low)
        assertTrue(low!!.noteName == "A" && low.octave == 1)
        assertTrue(abs(low.cents) <= 8.0)

        val high = detect(1760.0, TunerInstrument.CHROMATIC)
        assertNotNull("A6 was not detected", high)
        assertTrue(high!!.noteName == "A" && high.octave == 6)
        assertTrue(abs(high.cents) <= 8.0)
    }

    @Test
    fun silenceAndDcReturnNoPitch() {
        val silence = ShortArray(PitchDetector.ANALYSIS_SAMPLES)
        assertNull(detector.detect(silence, 55.0, 1760.0))

        val dc = ShortArray(PitchDetector.ANALYSIS_SAMPLES) { 8000 }
        assertNull(detector.detect(dc, 55.0, 1760.0))
    }

    @Test
    fun veryQuietSignalReturnsNoPitch() {
        val quiet = tone(440.0, amplitude = 0.0005)
        assertNull(detector.detect(quiet, 55.0, 1760.0))
    }

    @Test
    fun noiseReturnsNoPitch() {
        val random = Random(42)
        val noise = ShortArray(PitchDetector.ANALYSIS_SAMPLES) {
            (random.nextDouble() * 2.0 - 1.0).times(0.4 * Short.MAX_VALUE).roundToInt().toShort()
        }
        assertNull(detector.detect(noise, 55.0, 1760.0))
    }
}
