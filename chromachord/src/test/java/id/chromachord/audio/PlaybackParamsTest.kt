package id.chromachord.audio

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The rule under test is the one that broke 1.1.0: `setPlaybackParams` on a
 * prepared-but-idle player starts playback on some devices, so neither pitch nor
 * speed may be pushed there. Every test below that asserts "the player was not
 * touched" is guarding against a song playing by itself again.
 */
class PlaybackParamsTest {

    /** Records what the player was asked to do. */
    private class Recorder {
        val pitches = mutableListOf<Float>()
        val speeds = mutableListOf<Float>()
        var refusePitch = false
        var refuseSpeed = false

        fun setPitch(factor: Float) {
            if (refusePitch) throw IllegalStateException("nada ditolak")
            pitches += factor
        }

        fun setSpeed(speed: Float) {
            if (refuseSpeed) throw IllegalStateException("kecepatan ditolak")
            speeds += speed
        }
    }

    private fun params(recorder: Recorder) = PlaybackParams(recorder::setPitch, recorder::setSpeed)

    @Test
    fun `a transpose chosen while paused is not pushed`() {
        val recorder = Recorder()
        val params = params(recorder)

        assertFalse(params.apply(3, 1f, running = false))
        assertEquals(emptyList<Float>(), recorder.pitches)
        assertEquals(0, params.appliedTranspose)
    }

    @Test
    fun `a speed chosen while paused is not pushed`() {
        val recorder = Recorder()
        val params = params(recorder)

        assertFalse(params.apply(0, 0.75f, running = false))
        assertEquals(emptyList<Float>(), recorder.speeds)
        assertEquals(1f, params.appliedSpeed, 1e-6f)
    }

    @Test
    fun `a transpose chosen while playing is pushed`() {
        val recorder = Recorder()
        val params = params(recorder)

        assertTrue(params.apply(3, 1f, running = true))
        assertEquals(1, recorder.pitches.size)
        assertEquals(3, params.appliedTranspose)
        assertEquals(emptyList<Float>(), recorder.speeds)
    }

    @Test
    fun `the first start pushes both before any sound`() {
        val recorder = Recorder()
        val params = params(recorder)

        // Paused, but playback is being requested: this is the one moment an
        // idle player may be touched.
        assertTrue(params.apply(-2, 1.25f, running = false, starting = true))
        assertEquals(1, recorder.pitches.size)
        assertEquals(listOf(1.25f), recorder.speeds)
        assertEquals(-2, params.appliedTranspose)
        assertEquals(1.25f, params.appliedSpeed, 1e-6f)
    }

    @Test
    fun `the same values are not pushed twice`() {
        val recorder = Recorder()
        val params = params(recorder)

        params.apply(4, 1.5f, running = true)
        params.apply(4, 1.5f, running = true)
        params.apply(4, 1.5f, running = false, starting = true)
        assertEquals(1, recorder.pitches.size)
        assertEquals(1, recorder.speeds.size)
    }

    @Test
    fun `changing only the speed leaves the pitch alone`() {
        val recorder = Recorder()
        val params = params(recorder)
        params.apply(4, 1f, running = true)

        assertTrue(params.apply(4, 0.5f, running = true))
        assertEquals(1, recorder.pitches.size)
        assertEquals(listOf(0.5f), recorder.speeds)
    }

    @Test
    fun `a refused transpose leaves the player where it was`() {
        val recorder = Recorder().apply { refusePitch = true }
        val params = params(recorder)

        assertFalse(params.apply(5, 1f, running = true))
        assertTrue(params.transposeUnsupported)
        assertEquals(0, params.appliedTranspose)
    }

    @Test
    fun `a refused speed is marked without hiding the pitch`() {
        val recorder = Recorder().apply { refuseSpeed = true }
        val params = params(recorder)

        assertFalse(params.apply(2, 0.5f, running = true))
        assertTrue(params.speedUnsupported)
        // The pitch went through even though the speed did not.
        assertEquals(2, params.appliedTranspose)
        assertEquals(1, recorder.pitches.size)
        assertEquals(1f, params.appliedSpeed, 1e-6f)
    }

    @Test
    fun `a new source forgets both values and both refusals`() {
        val recorder = Recorder().apply {
            refusePitch = true
            refuseSpeed = true
        }
        val params = params(recorder)
        params.apply(5, 0.5f, running = true)

        recorder.refusePitch = false
        recorder.refuseSpeed = false
        params.reset()

        assertEquals(0, params.appliedTranspose)
        assertEquals(1f, params.appliedSpeed, 1e-6f)
        assertFalse(params.transposeUnsupported)
        assertFalse(params.speedUnsupported)
    }

    @Test
    fun `the factor is an equal-tempered ratio`() {
        assertEquals(1.0f, PlaybackParams.factor(0), 1e-6f)
        assertEquals(2.0f, PlaybackParams.factor(12), 1e-6f)
        assertEquals(0.5f, PlaybackParams.factor(-12), 1e-6f)
        // A whole tone up, the interval transpose 2 promises.
        assertEquals(1.122462f, PlaybackParams.factor(2), 1e-5f)
    }

    @Test
    fun `the menu runs from half to one and a half and keeps normal speed`() {
        assertEquals(listOf(0.5f, 0.75f, 1f, 1.25f, 1.5f), PlaybackParams.SPEEDS)
        assertTrue(PlaybackParams.SPEEDS.contains(1f))
        // Every preset must be reachable by the custom slider as well, or the
        // two controls would disagree about the same number.
        PlaybackParams.SPEEDS.forEach { preset ->
            assertEquals(preset, PlaybackParams.customSpeed(preset), 1e-6f)
        }
    }

    @Test
    fun `a custom speed is clamped to the range the player accepts`() {
        assertEquals(0.25f, PlaybackParams.customSpeed(0f), 1e-6f)
        assertEquals(0.25f, PlaybackParams.customSpeed(-2f), 1e-6f)
        assertEquals(2f, PlaybackParams.customSpeed(9f), 1e-6f)
        assertEquals(1f, PlaybackParams.customSpeed(Float.NaN), 1e-6f)
    }

    @Test
    fun `a custom speed lands on the fifth-of-a-tenth grid`() {
        assertEquals(0.85f, PlaybackParams.customSpeed(0.83f), 1e-6f)
        assertEquals(0.8f, PlaybackParams.customSpeed(0.81f), 1e-6f)
        assertEquals(1.35f, PlaybackParams.customSpeed(1.34f), 1e-6f)
        // Normal speed has to come back exactly, not as 1.0000001: the player
        // would otherwise be handed the same value twice.
        assertEquals(1f, PlaybackParams.customSpeed(1f), 0f)
    }

    @Test
    fun `the slider has one stop per grid value between its ends`() {
        // 0,25 .. 2,00 in fifths of a tenth is 36 values, so 34 stops between
        // the two ends.
        assertEquals(34, PlaybackParams.SPEED_STEPS)
        assertEquals(0.05f, PlaybackParams.SPEED_STEP, 1e-9f)
        assertEquals(0.25f, PlaybackParams.MIN_SPEED, 1e-9f)
        assertEquals(2f, PlaybackParams.MAX_SPEED, 1e-9f)
    }
}
