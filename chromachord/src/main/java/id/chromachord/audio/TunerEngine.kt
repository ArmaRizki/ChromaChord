package id.chromachord.audio

import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Streams microphone audio into [PitchDetector] while the tuner screen is
 * open.
 *
 * Nothing is recorded or written anywhere: one in-memory sliding window of
 * PCM16 samples is overwritten as audio arrives. [stop] tells the blocking
 * read to return, and the worker releases the microphone in its `finally`
 * block. The caller is responsible for holding `RECORD_AUDIO` before [start].
 *
 * [onFrame] and [onError] are invoked on the worker thread; the screen hops
 * back to the main thread before touching Compose state.
 */
class TunerEngine {
    private val lock = Any()
    private var worker: Worker? = null

    @Volatile
    private var referenceHz: Double = TunerNotes.DEFAULT_REFERENCE_HZ

    /** Sets the A4 reference pitch used to name notes and compute cents. */
    fun setReferenceHz(value: Double) {
        referenceHz = TunerNotes.sanitizeReferenceHz(value)
    }

    /** Starts listening. Returns `false` when already running. */
    fun start(onFrame: (TunerFrame) -> Unit, onError: () -> Unit = {}): Boolean {
        synchronized(lock) {
            if (worker != null) return false
            val next = Worker(onFrame, onError)
            worker = next
            next.start()
            return true
        }
    }

    /** Stops listening and asks the worker to release the microphone. */
    fun stop() {
        val current = synchronized(lock) {
            val old = worker
            worker = null
            old
        }
        current?.shutdown()
    }

    private inner class Worker(
        private val onFrame: (TunerFrame) -> Unit,
        private val onError: () -> Unit,
    ) : Thread("ChromaChord-tuner") {
        private val running = AtomicBoolean(true)

        @Volatile
        private var activeRecord: AudioRecord? = null

        fun shutdown() {
            running.set(false)
            // AudioRecord.stop() makes a blocked read() return promptly. It is
            // safe to call while another thread is inside read().
            runCatching { activeRecord?.stop() }
        }

        override fun run() {
            runCatching { android.os.Process.setThreadPriority(android.os.Process.THREAD_PRIORITY_AUDIO) }
            val minBuffer = try {
                AudioRecord.getMinBufferSize(
                    PitchDetector.SAMPLE_RATE_HZ,
                    AudioFormat.CHANNEL_IN_MONO,
                    AudioFormat.ENCODING_PCM_16BIT,
                )
            } catch (_: Exception) {
                return fail()
            }
            if (minBuffer <= 0) return fail()

            val bufferBytes = maxOf(minBuffer * 2, READ_CHUNK * 2 * 2)
            val record = openRecord(bufferBytes) ?: return fail()
            activeRecord = record
            if (!running.get()) {
                release(record)
                return
            }

            try {
                val detector = PitchDetector()
                val window = ShortArray(PitchDetector.ANALYSIS_SAMPLES)
                val chunk = ShortArray(READ_CHUNK)
                val pcm = ShortArray(PitchDetector.ANALYSIS_SAMPLES)
                var filled = 0
                var smoothedDb = TunerLevel.FLOOR_DB

                while (running.get()) {
                    val read = try {
                        record.read(chunk, 0, chunk.size)
                    } catch (_: Exception) {
                        if (running.get()) -1 else 0
                    }
                    if (read < 0) {
                        if (running.get()) fail()
                        break
                    }
                    if (read == 0) continue

                    // Slide the rolling window left and append the new chunk.
                    val incoming = minOf(read, PitchDetector.ANALYSIS_SAMPLES)
                    val excess = maxOf(0, filled + incoming - PitchDetector.ANALYSIS_SAMPLES)
                    val keep = filled - excess
                    if (keep > 0) System.arraycopy(window, excess, window, 0, keep)
                    System.arraycopy(chunk, 0, window, keep, incoming)
                    filled = keep + incoming

                    if (filled < PitchDetector.ANALYSIS_SAMPLES) continue
                    System.arraycopy(window, 0, pcm, 0, pcm.size)
                    val pitch = detector.detect(
                        input = pcm,
                        minFrequencyHz = TunerNotes.MIN_FREQUENCY_HZ,
                        maxFrequencyHz = TunerNotes.MAX_FREQUENCY_HZ,
                    )
                    smoothedDb = TunerLevel.smoothLevel(smoothedDb, TunerLevel.levelDb(pcm))
                    if (!running.get()) break
                    val reference = referenceHz
                    onFrame(
                        TunerFrame(
                            reading = pitch?.let { TunerNotes.fromPitch(it, reference) },
                            levelDb = smoothedDb,
                        ),
                    )
                }
            } catch (_: SecurityException) {
                if (running.get()) fail()
            } catch (_: IllegalStateException) {
                if (running.get()) fail()
            } finally {
                activeRecord = null
                release(record)
            }
        }

        private fun fail() {
            if (!running.get()) return
            running.set(false)
            onError()
        }
    }

    private fun release(record: AudioRecord) {
        runCatching { record.stop() }
        runCatching { record.release() }
    }

    private fun openRecord(bufferBytes: Int): AudioRecord? {
        // UNPROCESSED turns off automatic gain and noise suppression, which
        // keeps pitch stable. Not every device implements it, so fall back to
        // voice recognition (also unprocessed on most devices) and then to the
        // plain microphone source. Start is attempted here too: a source can
        // initialize and still refuse to start on some devices.
        for (source in SOURCES) {
            val record = try {
                AudioRecord(
                    source,
                    PitchDetector.SAMPLE_RATE_HZ,
                    AudioFormat.CHANNEL_IN_MONO,
                    AudioFormat.ENCODING_PCM_16BIT,
                    bufferBytes,
                )
            } catch (_: Exception) {
                null
            }
            if (record == null || record.state != AudioRecord.STATE_INITIALIZED) {
                record?.let { release(it) }
                continue
            }
            val started = try {
                record.startRecording()
                record.recordingState == AudioRecord.RECORDSTATE_RECORDING
            } catch (_: Exception) {
                false
            }
            if (started) return record
            release(record)
        }
        return null
    }

    private companion object {
        /** 2048 samples at 44.1 kHz: one analysis update every ~46 ms. */
        const val READ_CHUNK = 2048

        val SOURCES = intArrayOf(
            MediaRecorder.AudioSource.UNPROCESSED,
            MediaRecorder.AudioSource.VOICE_RECOGNITION,
            MediaRecorder.AudioSource.MIC,
        )
    }
}
