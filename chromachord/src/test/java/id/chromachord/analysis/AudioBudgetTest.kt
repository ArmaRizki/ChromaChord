package id.chromachord.analysis

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The duration guard, checked against the measurements it was derived from.
 *
 * The numbers are not hypothetical: on the 3.8 GB emulator a 366 s file peaked
 * at 1.98 GB and completed, while a 480 s file was killed by `lowmemorykiller`.
 * Whatever the formula becomes, it has to keep accepting the first and refusing
 * the second on that device.
 */
class AudioBudgetTest {

    /** `MemTotal` of the `Medium_Phone_API_37.0` emulator, in bytes. */
    private val emulatorRam = 4_005_308L * 1024

    @Test
    fun `the file that was measured to finish is accepted`() {
        assertTrue(AudioBudget.maxSeconds(emulatorRam) > 366)
    }

    @Test
    fun `the file that was measured to be killed is refused`() {
        assertTrue(AudioBudget.maxSeconds(emulatorRam) < 480)
    }

    @Test
    fun `the emulator lands near seven minutes`() {
        assertEquals(439, AudioBudget.maxSeconds(emulatorRam))
    }

    @Test
    fun `a two gigabyte phone gets a much shorter limit`() {
        // 2 GB is the low end of what Android 11+ ships on; the guard must
        // shrink with it rather than assume the emulator's RAM.
        assertEquals(214, AudioBudget.maxSeconds(2_000_000_000L))
    }

    @Test
    fun `more ram means more time, never less`() {
        val ram = listOf(1_000_000_000L, 2_000_000_000L, 4_000_000_000L, 8_000_000_000L)
        val limits = ram.map { AudioBudget.maxSeconds(it) }
        assertEquals(limits.sorted(), limits)
    }

    @Test
    fun `a large device still stops at the hard ceiling`() {
        // 64 GB would work out to nearly two hours; the ceiling is a policy,
        // not arithmetic, so it has to hold on its own.
        assertEquals(AudioBudget.HARD_MAX_SECONDS, AudioBudget.maxSeconds(64_000_000_000L))
    }

    @Test
    fun `an unknown ram reading falls back to the floor`() {
        // `getMemoryInfo` can report zero on unusual devices; a zero limit
        // would refuse every file, which is worse than a small one.
        assertEquals(AudioBudget.MIN_SECONDS, AudioBudget.maxSeconds(0L))
        assertEquals(AudioBudget.MIN_SECONDS, AudioBudget.maxSeconds(-1L))
    }

    @Test
    fun `a tiny device still analyses a short clip`() {
        assertEquals(AudioBudget.MIN_SECONDS, AudioBudget.maxSeconds(100_000_000L))
    }
}
