package id.chromachord.audio

import kotlin.math.pow

/**
 * Remembers the pitch and speed the player holds, and decides when they may be
 * changed.
 *
 * The rule this class exists for: `MediaPlayer.setPlaybackParams` must never be
 * called on a player that is not running. On several devices — the x86_64
 * emulator among them — that call starts playback. That is how 1.1.0 shipped a
 * bug where a song played by itself: the pitch was pushed at transpose 0 the
 * moment the player finished preparing, so opening a file, or finishing an
 * analysis, started the audio.
 *
 * So a transpose or speed chosen while paused is not applied immediately. It
 * waits, and is applied when playback is requested, just before `start()`.
 *
 * The two are pushed separately, one field at a time, because a refusal is
 * otherwise impossible to attribute: a codec that cannot time-stretch would
 * look exactly like one that cannot change pitch.
 */
class PlaybackParams(
    /** Hands a pitch factor to the player; throwing means the device refused. */
    private val setPitch: (Float) -> Unit,
    /** Hands a speed factor to the player; throwing means the device refused. */
    private val setSpeed: (Float) -> Unit,
) {
    /** Semitones the player holds right now. 0 is the player's own default. */
    var appliedTranspose: Int = 0
        private set

    /** Speed the player holds right now. 1 is the player's own default. */
    var appliedSpeed: Float = 1f
        private set

    /** True when the last transpose attempt was refused, so the UI can say so. */
    var transposeUnsupported: Boolean = false
        private set

    /** True when the last speed attempt was refused. */
    var speedUnsupported: Boolean = false
        private set

    /** The source was reset, so the player is back at its own defaults. */
    fun reset() {
        appliedTranspose = 0
        appliedSpeed = 1f
        transposeUnsupported = false
        speedUnsupported = false
    }

    /**
     * Makes the player hold [transpose] and [speed].
     *
     * [running] is whether the player is playing; [starting] whether it is about
     * to. When neither holds nothing is touched and `false` comes back: the
     * change has to wait for playback, and pushing it now could start the song.
     *
     * Returns `true` when the player holds both afterwards.
     */
    fun apply(
        transpose: Int,
        speed: Float,
        running: Boolean,
        starting: Boolean = false,
    ): Boolean {
        if (transpose == appliedTranspose && speed == appliedSpeed) return true
        if (!running && !starting) return false

        var held = true
        if (transpose != appliedTranspose) {
            val accepted = runCatching { setPitch(factor(transpose)) }.isSuccess
            transposeUnsupported = !accepted
            if (accepted) appliedTranspose = transpose else held = false
        }
        if (speed != appliedSpeed) {
            val accepted = runCatching { setSpeed(speed) }.isSuccess
            speedUnsupported = !accepted
            if (accepted) appliedSpeed = speed else held = false
        }
        return held
    }

    companion object {
        /**
         * The speeds the play button offers, in cycle order.
         *
         * Nothing below half speed: whole chords stop being recognisable, and
         * `setPlaybackParams` refuses it on more codecs than it accepts.
         */
        val SPEEDS: List<Float> = listOf(0.5f, 0.75f, 1f, 1.25f, 1.5f)

        /** The speed a tap moves from [current] to, wrapping back to the first. */
        fun nextSpeed(current: Float): Float {
            val index = SPEEDS.indexOf(current)
            return if (index < 0) 1f else SPEEDS[(index + 1) % SPEEDS.size]
        }

        /** Equal-tempered ratio for [semitones]: `2^(n/12)`. */
        fun factor(semitones: Int): Float = 2.0.pow(semitones / 12.0).toFloat()
    }
}
