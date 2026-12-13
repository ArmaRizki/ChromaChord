package id.chromachord.analysis

/**
 * How long a file may be before one analysis would not fit in memory.
 *
 * The engine's peak is not the audio: it is the ONNX graph. The whole song goes
 * in as one `[frames, 288]` tensor, and the 50 `Conv` layers keep activations
 * for every frame, so peak memory grows linearly with duration. Measured on the
 * 3.8 GB emulator, 366 s of audio peaked at 1.98 GB — 5.4 MB per second — and
 * an 8-minute file was killed by `lowmemorykiller` rather than raising
 * `OutOfMemoryError`, which is why the app has to refuse the file up front
 * instead of catching a failure.
 *
 * This object is pure arithmetic on purpose: it is the part worth a unit test,
 * and reading the device's RAM lives in `deviceTotalRamBytes`.
 */
object AudioBudget {
    /**
     * Peak bytes per second of audio. Measured, not assumed: 1.98 GB at 366 s.
     * Rounded up, because under-estimating is what gets the process killed.
     */
    const val BYTES_PER_SECOND = 5_600_000L

    /**
     * Share of physical RAM one analysis may take.
     *
     * 1.0 is what the measurements show the process will actually reach before
     * the kernel intervenes; 0.6 leaves the rest of the system its working set,
     * so analysing a song does not evict the launcher or the keyboard.
     */
    const val RAM_FRACTION = 0.60

    /** No file is accepted past this, however much RAM the device reports. */
    const val HARD_MAX_SECONDS = 30 * 60

    /** Files this short always pass, even where the formula is pessimistic. */
    const val MIN_SECONDS = 30

    /** Longest audio, in whole seconds, that this much RAM can analyse. */
    fun maxSeconds(totalRamBytes: Long): Int {
        if (totalRamBytes <= 0L) return MIN_SECONDS
        val budget = (totalRamBytes * RAM_FRACTION).toLong()
        return (budget / BYTES_PER_SECOND).toInt().coerceIn(MIN_SECONDS, HARD_MAX_SECONDS)
    }
}
