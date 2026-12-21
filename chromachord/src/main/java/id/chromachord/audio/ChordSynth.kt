package id.chromachord.audio

import kotlin.math.abs
import kotlin.math.exp
import kotlin.math.pow
import kotlin.math.roundToInt
import kotlin.random.Random

/**
 * A short plucked-string preview rendered as 16-bit mono PCM.
 *
 * Karplus-Strong is small enough to keep in the app and needs no audio assets:
 * each string starts as a noise burst that circulates through an averaging
 * delay line, which gives the quick attack and fast high-frequency decay of a
 * plucked string. Six strings entered at slightly different times make a strum.
 */
object ChordSynth {
    const val SAMPLE_RATE = 44_100

    /** Audible body plus a short silent tail for the release fade. */
    private const val BODY_SECONDS = 1.35
    private const val TAIL_SECONDS = 0.12
    private const val STRING_DECAY = 0.99995
    private const val BODY_DECAY = 0.5
    private const val ATTACK_SECONDS = 0.004
    private const val FADE_SECONDS = 0.08
    private const val PEAK = 0.65

    fun render(notes: List<ChordNote>, a4Hz: Double = 440.0): ShortArray {
        if (notes.isEmpty()) return ShortArray(0)

        val total = (SAMPLE_RATE * (BODY_SECONDS + TAIL_SECONDS)).toInt()
        val mix = DoubleArray(total)
        val seed = notes.fold(17) { acc, note -> acc * 31 + note.midi }
        val random = Random(seed)

        for (note in notes) {
            val start = (note.delayMs / 1000.0 * SAMPLE_RATE).toInt()
                .coerceIn(0, total - 1)
            val frequency = a4Hz * 2.0.pow((note.midi - 69) / 12.0)
            if (!frequency.isFinite() || frequency <= 0.0) continue
            val delay = (SAMPLE_RATE / frequency).roundToInt().coerceAtLeast(2)
            val ring = DoubleArray(delay) { random.nextDouble(-1.0, 1.0) }
            var cursor = 0
            val length = (SAMPLE_RATE * BODY_SECONDS).toInt().coerceAtMost(total - start)
            for (i in 0 until length) {
                val current = ring[cursor]
                val next = ring[(cursor + 1) % delay]
                ring[cursor] = 0.5 * (current + next) * STRING_DECAY
                cursor = (cursor + 1) % delay

                val seconds = i.toDouble() / SAMPLE_RATE
                val attack = (seconds / ATTACK_SECONDS).coerceAtMost(1.0)
                val envelope = exp(-seconds / BODY_DECAY) * attack
                mix[start + i] += current * envelope
            }
        }

        var peak = 0.0
        for (sample in mix) {
            if (abs(sample) > peak) peak = abs(sample)
        }
        val gain = if (peak > 0.0) PEAK / peak else 0.0
        val fadeSamples = (SAMPLE_RATE * FADE_SECONDS).toInt()
        return ShortArray(total) { index ->
            val fade = if (index >= total - fadeSamples) {
                (total - index).toDouble() / fadeSamples
            } else {
                1.0
            }
            (mix[index] * gain * fade * 32767.0)
                .roundToInt()
                .coerceIn(Short.MIN_VALUE.toInt(), Short.MAX_VALUE.toInt())
                .toShort()
        }
    }
}
