package id.chromachord.audio

import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioTrack
import android.os.Handler
import android.os.Looper
import java.util.concurrent.Executors

/**
 * Plays one short chord preview at a time.
 *
 * Synthesis runs on a private worker so tapping a chord never stalls the
 * frame loop. A new tap cancels the previous preview, and the static
 * [AudioTrack] is released after it finishes or when the screen goes away.
 */
class ChordPreviewPlayer(
    private val onPlayingChanged: (Int?) -> Unit,
) {
    private val worker = Executors.newSingleThreadExecutor { task ->
        Thread(task, "chord-preview").apply { isDaemon = true }
    }
    private val main = Handler(Looper.getMainLooper())
    private val lock = Any()

    private var generation = 0
    private var current: AudioTrack? = null
    private var currentIndex: Int? = null
    private var released = false

    fun play(index: Int, notes: List<ChordNote>) {
        if (notes.isEmpty()) return

        var old: AudioTrack? = null
        val token = synchronized(lock) {
            if (released) return
            generation++
            old = current
            current = null
            currentIndex = index
            generation
        }
        old?.let(::releaseTrack)
        onPlayingChanged(index)

        worker.execute {
            if (!isCurrent(token)) return@execute
            val pcm = ChordSynth.render(notes)
            if (pcm.isEmpty()) {
                finishFromWorker(token)
                return@execute
            }
            val track = createTrack(pcm)
            if (track == null) {
                finishFromWorker(token)
                return@execute
            }

            val accepted = synchronized(lock) {
                if (!released && token == generation) {
                    current = track
                    true
                } else {
                    false
                }
            }
            if (!accepted) {
                releaseTrack(track)
                return@execute
            }

            if (runCatching { track.play() }.isFailure) {
                finishFromWorker(token)
                return@execute
            }
            val durationMs = pcm.size * 1000L / ChordSynth.SAMPLE_RATE
            // The token check makes a stale timer harmless, so a slow worker
            // from an earlier tap can never cut off the current preview.
            main.postDelayed({ finishIfCurrent(token) }, durationMs + 100L)
        }
    }

    fun stop() {
        var old: AudioTrack? = null
        var changed = false
        synchronized(lock) {
            if (released) return
            generation++
            old = current
            current = null
            changed = currentIndex != null
            currentIndex = null
        }
        old?.let(::releaseTrack)
        if (changed) onPlayingChanged(null)
    }

    fun release() {
        var old: AudioTrack? = null
        synchronized(lock) {
            if (released) return
            released = true
            generation++
            old = current
            current = null
            currentIndex = null
        }
        old?.let(::releaseTrack)
        worker.shutdownNow()
    }

    private fun isCurrent(token: Int): Boolean = synchronized(lock) {
        !released && token == generation
    }

    private fun finishFromWorker(token: Int) {
        main.post { finishIfCurrent(token) }
    }

    private fun finishIfCurrent(token: Int) {
        var old: AudioTrack? = null
        var changed = false
        synchronized(lock) {
            if (!released && token == generation) {
                generation++
                old = current
                current = null
                changed = currentIndex != null
                currentIndex = null
            }
        }
        old?.let(::releaseTrack)
        if (changed) onPlayingChanged(null)
    }

    private fun createTrack(pcm: ShortArray): AudioTrack? {
        val attributes = AudioAttributes.Builder()
            .setUsage(AudioAttributes.USAGE_MEDIA)
            .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
            .build()
        val format = AudioFormat.Builder()
            .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
            .setSampleRate(ChordSynth.SAMPLE_RATE)
            .setChannelMask(AudioFormat.CHANNEL_OUT_MONO)
            .build()
        val track = runCatching {
            AudioTrack.Builder()
                .setAudioAttributes(attributes)
                .setAudioFormat(format)
                .setTransferMode(AudioTrack.MODE_STATIC)
                .setBufferSizeInBytes(pcm.size * 2)
                .build()
        }.getOrNull() ?: return null

        val written = runCatching { track.write(pcm, 0, pcm.size) }.getOrElse { -1 }
        if (written <= 0) {
            releaseTrack(track)
            return null
        }
        runCatching { track.setVolume(0.8f) }
        return track
    }

    private fun releaseTrack(track: AudioTrack) {
        runCatching { track.stop() }
        runCatching { track.release() }
    }
}
