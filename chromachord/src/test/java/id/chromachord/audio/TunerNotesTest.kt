package id.chromachord.audio

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class TunerNotesTest {
    @Test
    fun a4IsTheReference() {
        val note = TunerNotes.fromPitch(PitchReading(440.0, 0.99))
        assertEquals("A", note.noteName)
        assertEquals(4, note.octave)
        assertEquals(69, note.midi)
        assertEquals(0.0, note.cents, 1e-9)
        assertTrue(note.inTune)
        assertFalse(note.needsTuneUp)
        assertFalse(note.needsTuneDown)
    }

    @Test
    fun noteNamesAndOctavesFollowEqualTemperament() {
        val cases = listOf(
            Triple(60, "C", 4),
            Triple(61, "C#", 4),
            Triple(64, "E", 4),
            Triple(70, "A#", 4),
            Triple(71, "B", 4),
            Triple(72, "C", 5),
            Triple(40, "E", 2),
        )
        for ((midi, name, octave) in cases) {
            val note = TunerNotes.fromPitch(PitchReading(TunerNotes.frequencyForMidi(midi), 0.99))
            assertEquals(name, note.noteName)
            assertEquals(octave, note.octave)
            assertEquals(midi, note.midi)
            assertEquals(0.0, note.cents, 1e-6)
        }
    }

    @Test
    fun positiveCentsMeanSharpAndNegativeMeanFlat() {
        val sharp = TunerNotes.fromPitch(
            PitchReading(440.0 * Math.pow(2.0, 20.0 / 1200.0), 0.99),
        )
        assertTrue(sharp.needsTuneDown)
        assertFalse(sharp.needsTuneUp)
        assertFalse(sharp.inTune)
        assertEquals(20.0, sharp.cents, 1e-6)

        val flat = TunerNotes.fromPitch(
            PitchReading(440.0 * Math.pow(2.0, -20.0 / 1200.0), 0.99),
        )
        assertTrue(flat.needsTuneUp)
        assertFalse(flat.needsTuneDown)
        assertFalse(flat.inTune)
        assertEquals(-20.0, flat.cents, 1e-6)
    }

    @Test
    fun inTuneBoundaryIsFiveCents() {
        val base = TunerNotes.fromPitch(PitchReading(440.0, 0.99))
        assertTrue(base.copy(cents = 5.0).inTune)
        assertTrue(base.copy(cents = -5.0).inTune)
        assertFalse(base.copy(cents = 5.01).inTune)
        assertTrue(base.copy(cents = 5.01).needsTuneDown)
        assertFalse(base.copy(cents = -5.01).inTune)
        assertTrue(base.copy(cents = -5.01).needsTuneUp)
    }

    @Test
    fun customA4ReferenceShiftsNotesAndCents() {
        val reference = 442.0
        assertEquals(reference, TunerNotes.frequencyForMidi(69, reference), 1e-9)

        val tuned = TunerNotes.fromPitch(PitchReading(reference, 0.99), reference)
        assertEquals("A", tuned.noteName)
        assertEquals(4, tuned.octave)
        assertEquals(69, tuned.midi)
        assertEquals(0.0, tuned.cents, 1e-9)
        assertTrue(tuned.inTune)

        val againstDefault = TunerNotes.fromPitch(PitchReading(reference, 0.99))
        val expectedCents = 1200.0 * Math.log(reference / 440.0) / Math.log(2.0)
        assertEquals(expectedCents, againstDefault.cents, 1e-6)
        assertEquals("A", againstDefault.noteName)
        assertEquals(4, againstDefault.octave)
        assertTrue(againstDefault.needsTuneDown)
    }

    @Test
    fun equalTemperamentFollowsCustomReference() {
        val reference = 432.0
        val cases = listOf(
            Triple(60, "C", 4),
            Triple(61, "C#", 4),
            Triple(69, "A", 4),
            Triple(72, "C", 5),
        )
        for ((midi, name, octave) in cases) {
            val frequency = TunerNotes.frequencyForMidi(midi, reference)
            val note = TunerNotes.fromPitch(PitchReading(frequency, 0.99), reference)
            assertEquals(name, note.noteName)
            assertEquals(octave, note.octave)
            assertEquals(midi, note.midi)
            assertEquals(0.0, note.cents, 1e-6)
        }
        assertEquals(432.0, TunerNotes.frequencyForMidi(69, reference), 1e-9)
    }

    @Test
    fun referenceRangeIs400To480AndInvalidValuesFallBackTo440() {
        assertEquals(400.0, TunerNotes.sanitizeReferenceHz(100.0), 0.0)
        assertEquals(480.0, TunerNotes.sanitizeReferenceHz(900.0), 0.0)
        assertEquals(440.0, TunerNotes.sanitizeReferenceHz(Double.NaN), 0.0)
        assertEquals(440.0, TunerNotes.sanitizeReferenceHz(Double.POSITIVE_INFINITY), 0.0)
        assertEquals(442.0, TunerNotes.sanitizeReferenceHz(442.0), 0.0)

        assertEquals(400.0, TunerNotes.frequencyForMidi(69, 1.0), 1e-9)
        assertEquals(480.0, TunerNotes.frequencyForMidi(69, 999.0), 1e-9)
        assertEquals(440.0, TunerNotes.frequencyForMidi(69, Double.NaN), 1e-9)
        val clamped = TunerNotes.fromPitch(PitchReading(480.0, 0.99), 999.0)
        assertEquals("A", clamped.noteName)
        assertEquals(0.0, clamped.cents, 1e-9)
    }

    @Test
    fun chromaticRangeCoversPianoAndCommonInstruments() {
        assertTrue(TunerNotes.MIN_FREQUENCY_HZ <= 55.0)
        assertTrue(TunerNotes.MAX_FREQUENCY_HZ >= 1760.0)
        assertTrue(TunerNotes.MIN_FREQUENCY_HZ < 82.4069)
        assertTrue(TunerNotes.MAX_FREQUENCY_HZ > 1318.5102)
    }
}
