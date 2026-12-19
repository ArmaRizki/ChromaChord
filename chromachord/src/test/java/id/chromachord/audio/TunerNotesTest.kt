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
    fun onlyChromaticAndGuitarModesExist() {
        assertEquals(
            listOf(TunerInstrument.CHROMATIC, TunerInstrument.GUITAR),
            TunerInstrument.entries.toList(),
        )
        assertTrue(TunerInstrument.GUITAR.minFrequencyHz <= 82.4069)
        assertTrue(TunerInstrument.GUITAR.maxFrequencyHz >= 1318.5102)
        assertTrue(TunerInstrument.CHROMATIC.minFrequencyHz < TunerInstrument.GUITAR.minFrequencyHz)
        assertTrue(TunerInstrument.CHROMATIC.maxFrequencyHz > TunerInstrument.GUITAR.maxFrequencyHz)
    }
}
