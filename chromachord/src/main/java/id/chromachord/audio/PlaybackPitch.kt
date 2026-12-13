package id.chromachord.audio

import kotlin.math.pow

/**
 * Remembers the pitch the player holds, and decides when it may be changed.
 *
 * The rule this class exists for: `MediaPlayer.setPlaybackParams` must never be
 * called on a player that is not running. On several devices — the x86_64
 * emulator among them — that call starts playback. That is how 1.1.0 shipped a
 * bug where a song played by itself: the pitch was pushed at transpose 0 the
 * moment the player finished preparing, so opening a file, or finishing an
 * analysis, started the audio.
 *
 * So a transpose chosen while paused is not applied immediately. It waits, and
 * is applied when playback is requested, just before `start()`.
 */
class PlaybackPitch(
    /** Hands a pitch factor to the player; throwing means the device refused. */
    private val setPitch: (Float) -> Unit,
) {
    /** Semitones the player holds right now. 0 is the player's own default. */
    var applied: Int = 0
        private set

    /** True when the last attempt was refused, so the UI can say so. */
    var unsupported: Boolean = false
        private set

    /** The source was reset, so the player is back at its own pitch. */
    fun reset() {
        applied = 0
        unsupported = false
    }

    /**
     * Makes the player hold [semitones].
     *
     * [running] is whether the player is playing; [starting] whether it is about
     * to. When neither holds nothing is touched and `false` comes back: the
     * change has to wait for playback, and pushing it now could start the song.
     *
     * Returns `true` when the player holds [semitones] afterwards.
     */
    fun apply(semitones: Int, running: Boolean, starting: Boolean = false): Boolean {
        if (semitones == applied) return true
        if (!running && !starting) return false
        val accepted = runCatching { setPitch(factor(semitones)) }.isSuccess
        unsupported = !accepted
        if (accepted) applied = semitones
        return accepted
    }

    companion object {
        /** Equal-tempered ratio for [semitones]: `2^(n/12)`. */
        fun factor(semitones: Int): Float = 2.0.pow(semitones / 12.0).toFloat()
    }
}
