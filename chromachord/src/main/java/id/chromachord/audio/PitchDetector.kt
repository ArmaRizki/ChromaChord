package id.chromachord.audio

import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.sqrt

/** One pitch measured from microphone audio. */
data class PitchReading(
    val frequencyHz: Double,
    /** YIN confidence: 1 is a perfectly periodic signal, 0 is noise. */
    val confidence: Double,
)

/**
 * Monophonic pitch detector using the YIN cumulative mean normalized
 * difference function.
 *
 * Only the microphone stream is analysed: the tuner never touches the chord
 * engine or its model. Audio is decimated by 2 before analysis (44.1 kHz
 * becomes 22.05 kHz), which is plenty for the 55–1760 Hz tuning range and
 * keeps the inner difference loop cheap enough to run about 20 times a second
 * on a phone.
 *
 * The detector is stateless apart from its scratch buffers, so a single
 * instance can be reused for every frame; [detect] is called from one worker
 * thread at a time.
 */
class PitchDetector(
    private val sampleRateHz: Int = SAMPLE_RATE_HZ,
) {
    init {
        require(sampleRateHz > 0) { "sample rate must be positive" }
    }

    private val decimation = if (sampleRateHz >= 32_000) 2 else 1
    private val analysisRate = sampleRateHz.toDouble() / decimation
    private val maxDecimatedSamples = ANALYSIS_SAMPLES / decimation
    private val samples = FloatArray(maxDecimatedSamples)
    private val diff = DoubleArray(maxDecimatedSamples / 2 + 2)
    private val normalized = DoubleArray(maxDecimatedSamples / 2 + 2)

    /**
     * Finds the fundamental frequency in the newest part of [input].
     *
     * At least [ANALYSIS_SAMPLES] samples are read from the end of the array;
     * callers normally pass exactly that many. Returns `null` for silence,
     * noise, or a pitch outside the given range.
     */
    fun detect(
        input: ShortArray,
        minFrequencyHz: Double,
        maxFrequencyHz: Double,
        length: Int = input.size,
    ): PitchReading? {
        require(minFrequencyHz > 0.0 && maxFrequencyHz > minFrequencyHz)
        val available = minOf(length, input.size)
        val count = minOf(available, ANALYSIS_SAMPLES)
        if (count < MIN_SAMPLES) return null

        val start = available - count
        val frameCount = count / decimation
        if (frameCount < MIN_SAMPLES / decimation) return null

        // Average pairs when decimating: a cheap low-pass that keeps the
        // fundamental and rejects most of the energy above the new Nyquist.
        var mean = 0.0
        for (i in 0 until frameCount) {
            val base = start + i * decimation
            val value = if (decimation == 2) {
                (input[base].toDouble() + input[base + 1].toDouble()) * 0.5
            } else {
                input[base].toDouble()
            }
            samples[i] = value.toFloat()
            mean += value
        }
        mean /= frameCount
        var energy = 0.0
        val invFullScale = 1.0 / 32768.0
        for (i in 0 until frameCount) {
            val zeroBased = (samples[i] - mean) * invFullScale
            samples[i] = zeroBased.toFloat()
            energy += zeroBased * zeroBased
        }
        val rms = sqrt(energy / frameCount)
        if (!rms.isFinite() || rms < MIN_RMS) return null

        val tauMin = maxOf(MIN_TAU, floor(analysisRate / maxFrequencyHz).toInt())
        val tauMax = minOf(frameCount / 2, ceil(analysisRate / minFrequencyHz).toInt())
        if (tauMax <= tauMin + 2) return null

        val window = frameCount - tauMax
        diff[0] = 0.0
        for (tau in 1..tauMax) {
            var sum = 0.0
            var j = 0
            while (j < window) {
                val delta = samples[j] - samples[j + tau]
                sum += delta * delta
                j++
            }
            diff[tau] = sum
        }

        normalized[0] = 1.0
        var running = 0.0
        for (tau in 1..tauMax) {
            running += diff[tau]
            normalized[tau] = if (running > 0.0) diff[tau] * tau / running else 1.0
        }

        // First dip below the threshold wins, so a strong second harmonic does
        // not get picked as the octave.
        var bestTau = -1
        var tau = tauMin
        while (tau <= tauMax) {
            if (normalized[tau] < YIN_THRESHOLD) {
                while (tau + 1 <= tauMax && normalized[tau + 1] < normalized[tau]) {
                    tau++
                }
                bestTau = tau
                break
            }
            tau++
        }
        if (bestTau == -1) {
            var minValue = Double.MAX_VALUE
            for (candidate in tauMin..tauMax) {
                if (normalized[candidate] < minValue) {
                    minValue = normalized[candidate]
                    bestTau = candidate
                }
            }
            if (bestTau == -1 || normalized[bestTau] > MAX_CMNDF) return null
        }

        val confidence = (1.0 - normalized[bestTau]).coerceIn(0.0, 1.0)
        if (confidence < MIN_CONFIDENCE) return null

        var refinedTau = bestTau.toDouble()
        if (bestTau > 1 && bestTau < tauMax) {
            val before = diff[bestTau - 1]
            val current = diff[bestTau]
            val after = diff[bestTau + 1]
            val denominator = before - 2.0 * current + after
            if (abs(denominator) > 1e-12) {
                val shift = 0.5 * (before - after) / denominator
                refinedTau += shift.coerceIn(-1.0, 1.0)
            }
        }
        if (refinedTau <= 0.0) return null
        val frequency = analysisRate / refinedTau
        if (!frequency.isFinite() || frequency <= 0.0) return null
        // Parabolic interpolation can move a boundary pitch a hair outside the
        // requested window, so allow a small margin around the searched range.
        if (frequency < minFrequencyHz * 0.95 || frequency > maxFrequencyHz * 1.05) return null
        return PitchReading(frequency, confidence)
    }

    companion object {
        const val SAMPLE_RATE_HZ = 44_100
        const val ANALYSIS_SAMPLES = 4096

        private const val MIN_SAMPLES = 1024
        private const val MIN_TAU = 2
        private const val MIN_RMS = 0.0015
        private const val YIN_THRESHOLD = 0.15
        private const val MAX_CMNDF = 0.30
        private const val MIN_CONFIDENCE = 0.70
    }
}
