package id.chromachord.audio

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The rule under test is the one that broke 1.1.0: `setPlaybackParams` on a
 * prepared-but-idle player starts playback on some devices, so the pitch must
 * never be pushed there. Every test below that asserts "the player was not
 * touched" is guarding against a song playing by itself again.
 */
class PlaybackPitchTest {

    /** Records what the player was asked to do. */
    private class Recorder {
        val factors = mutableListOf<Float>()
        var refuse = false

        fun set(factor: Float) {
            if (refuse) throw IllegalStateException("ditolak")
            factors += factor
        }
    }

    @Test
    fun `a transpose chosen while paused is not pushed`() {
        val recorder = Recorder()
        val pitch = PlaybackPitch(recorder::set)

        assertFalse(pitch.apply(3, running = false))
        assertEquals(emptyList<Float>(), recorder.factors)
        assertEquals(0, pitch.applied)
    }

    @Test
    fun `a transpose chosen while playing is pushed`() {
        val recorder = Recorder()
        val pitch = PlaybackPitch(recorder::set)

        assertTrue(pitch.apply(3, running = true))
        assertEquals(1, recorder.factors.size)
        assertEquals(3, pitch.applied)
    }

    @Test
    fun `the first start pushes the transpose before any sound`() {
        val recorder = Recorder()
        val pitch = PlaybackPitch(recorder::set)

        // Paused, but playback is being requested: this is the one moment an
        // idle player may be touched.
        assertTrue(pitch.apply(-2, running = false, starting = true))
        assertEquals(1, recorder.factors.size)
        assertEquals(-2, pitch.applied)
    }

    @Test
    fun `the same transpose is not pushed twice`() {
        val recorder = Recorder()
        val pitch = PlaybackPitch(recorder::set)

        pitch.apply(4, running = true)
        pitch.apply(4, running = true)
        pitch.apply(4, running = false, starting = true)
        assertEquals(1, recorder.factors.size)
    }

    @Test
    fun `a refused change leaves the player where it was`() {
        val recorder = Recorder().apply { refuse = true }
        val pitch = PlaybackPitch(recorder::set)

        assertFalse(pitch.apply(5, running = true))
        assertTrue(pitch.unsupported)
        assertEquals(0, pitch.applied)
    }

    @Test
    fun `a new source forgets the pitch and the refusal`() {
        val recorder = Recorder().apply { refuse = true }
        val pitch = PlaybackPitch(recorder::set)
        pitch.apply(5, running = true)

        recorder.refuse = false
        pitch.reset()

        assertEquals(0, pitch.applied)
        assertFalse(pitch.unsupported)
    }

    @Test
    fun `the factor is an equal-tempered ratio`() {
        assertEquals(1.0f, PlaybackPitch.factor(0), 1e-6f)
        assertEquals(2.0f, PlaybackPitch.factor(12), 1e-6f)
        assertEquals(0.5f, PlaybackPitch.factor(-12), 1e-6f)
        // A whole tone up, the interval transpose 2 promises.
        assertEquals(1.122462f, PlaybackPitch.factor(2), 1e-5f)
    }
}
