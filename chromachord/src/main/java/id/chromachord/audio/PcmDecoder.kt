package id.chromachord.audio

import android.content.Context
import android.media.AudioFormat
import android.media.MediaCodec
import android.media.MediaExtractor
import android.media.MediaFormat
import android.net.Uri
import androidx.annotation.StringRes
import id.chromachord.R

/**
 * Thrown when a picked file cannot be turned into PCM.
 *
 * The message is a resource id, not a sentence: the decoder knows what went
 * wrong but not the user's language, so the screen that shows the error picks
 * the words.
 */
class AudioDecodeException(@param:StringRes val messageRes: Int) :
    Exception("audio decode failed (string resource $messageRes)")

/**
 * Thrown when a file is longer than this device can analyse in one pass.
 *
 * This is not a decode failure: the file is fine, the engine would just run out
 * of memory. It carries both numbers so the UI can say what the limit is
 * instead of showing a generic error. See `AudioBudget` for how the limit is
 * derived.
 */
class AudioTooLongException(
    /**
     * Length of the file, in whole seconds, or 0 when the decoder only knows
     * that it is too long — a container with no usable duration is caught
     * while appending, where the real length is not known yet.
     */
    val durationSec: Int,
    /** Longest file this device accepts. */
    val limitSec: Int,
) : Exception("audio is ${durationSec}s, this device allows ${limitSec}s")

/**
 * Decodes any file the system can play into interleaved 16-bit PCM.
 *
 * `MediaExtractor`/`MediaCodec` are used instead of a bundled decoder: they
 * cover every format the phone supports, including hardware-accelerated ones,
 * and keep the native library small.
 */
object PcmDecoder {
    /** Decoded audio plus the layout the samples are in. */
    class Pcm(
        val samples: ShortArray,
        /** Number of valid entries in [samples]; the array may be larger. */
        val count: Int,
        val sampleRate: Int,
        val channels: Int,
    )

    /**
     * Decode [uri], refusing anything longer than [maxSeconds].
     *
     * The duration is checked twice on purpose: once from the container, so an
     * obviously too-long file costs nothing, and once while appending, because
     * the container's duration can be missing, zero, or wrong — and it is the
     * sample count that decides how much memory the engine will need.
     */
    fun decode(
        context: Context,
        uri: Uri,
        maxSeconds: Int,
        onProgress: ((Float) -> Unit)? = null,
    ): Pcm {
        val extractor = MediaExtractor()
        try {
            val descriptor = context.contentResolver.openFileDescriptor(uri, "r")
                ?: throw AudioDecodeException(R.string.error_decode_open)
            descriptor.use { extractor.setDataSource(it.fileDescriptor) }

            var trackIndex = -1
            var format: MediaFormat? = null
            for (index in 0 until extractor.trackCount) {
                val candidate = extractor.getTrackFormat(index)
                val mime = candidate.getString(MediaFormat.KEY_MIME) ?: continue
                if (mime.startsWith("audio/")) {
                    trackIndex = index
                    format = candidate
                    break
                }
            }
            if (trackIndex < 0 || format == null) {
                throw AudioDecodeException(R.string.error_decode_no_audio)
            }
            extractor.selectTrack(trackIndex)

            val mime = format.getString(MediaFormat.KEY_MIME)
                ?: throw AudioDecodeException(R.string.error_decode_unknown_format)
            var sampleRate = format.getInteger(MediaFormat.KEY_SAMPLE_RATE)
            var channels = format.getInteger(MediaFormat.KEY_CHANNEL_COUNT)
            val durationUs =
                if (format.containsKey(MediaFormat.KEY_DURATION)) format.getLong(MediaFormat.KEY_DURATION) else 0L

            // Fail on the container's own duration first: a 12-minute file is
            // rejected in milliseconds, before a single sample is allocated.
            if (durationUs > maxSeconds * 1_000_000L) {
                throw AudioTooLongException(
                    durationSec = (durationUs / 1_000_000L).toInt(),
                    limitSec = maxSeconds,
                )
            }

            val codec = MediaCodec.createDecoderByType(mime)
            try {
                codec.configure(format, null, null, 0)
                codec.start()

                val builder = PcmBuilder(durationUs, sampleRate, channels, maxSeconds)
                val info = MediaCodec.BufferInfo()
                var inputDone = false
                var outputDone = false
                var floatOutput = false
                var lastReported = -1f

                while (!outputDone) {
                    if (!inputDone) {
                        val inputIndex = codec.dequeueInputBuffer(10_000)
                        if (inputIndex >= 0) {
                            val input = codec.getInputBuffer(inputIndex)
                                ?: throw AudioDecodeException(R.string.error_decode_input)
                            val size = extractor.readSampleData(input, 0)
                            if (size < 0) {
                                codec.queueInputBuffer(
                                    inputIndex,
                                    0,
                                    0,
                                    0,
                                    MediaCodec.BUFFER_FLAG_END_OF_STREAM,
                                )
                                inputDone = true
                            } else {
                                codec.queueInputBuffer(
                                    inputIndex,
                                    0,
                                    size,
                                    extractor.sampleTime,
                                    0,
                                )
                                extractor.advance()
                            }
                        }
                    }

                    when (val outputIndex = codec.dequeueOutputBuffer(info, 10_000)) {
                        MediaCodec.INFO_OUTPUT_FORMAT_CHANGED -> {
                            val output = codec.outputFormat
                            sampleRate = output.getInteger(MediaFormat.KEY_SAMPLE_RATE)
                            channels = output.getInteger(MediaFormat.KEY_CHANNEL_COUNT)
                            floatOutput = output.containsKey(MediaFormat.KEY_PCM_ENCODING) &&
                                output.getInteger(MediaFormat.KEY_PCM_ENCODING) ==
                                AudioFormat.ENCODING_PCM_FLOAT
                            builder.resize(sampleRate, channels)
                        }

                        MediaCodec.INFO_TRY_AGAIN_LATER -> Unit

                        else -> if (outputIndex >= 0) {
                            if (info.size > 0) {
                                val buffer = codec.getOutputBuffer(outputIndex)
                                    ?: throw AudioDecodeException(R.string.error_decode_output)
                                buffer.position(info.offset)
                                buffer.limit(info.offset + info.size)
                                if (floatOutput) {
                                    val floats = FloatArray(info.size / 4)
                                    buffer.asFloatBuffer().get(floats)
                                    builder.append(floats)
                                } else {
                                    val shorts = ShortArray(info.size / 2)
                                    buffer.asShortBuffer().get(shorts)
                                    builder.append(shorts)
                                }
                            }
                            codec.releaseOutputBuffer(outputIndex, false)
                            if (durationUs > 0 && onProgress != null) {
                                val fraction = (info.presentationTimeUs.toDouble() / durationUs)
                                    .coerceIn(0.0, 1.0)
                                    .toFloat()
                                if (fraction >= lastReported + 0.01f || fraction >= 1f) {
                                    lastReported = fraction
                                    onProgress(fraction)
                                }
                            }
                            if (info.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM != 0) {
                                outputDone = true
                            }
                        }
                    }
                }

                return builder.finish()
            } finally {
                runCatching { codec.stop() }
                codec.release()
            }
        } finally {
            extractor.release()
        }
    }

    /**
     * A growable interleaved sample buffer.
     *
     * It is sized from the container duration up front, so a normal song never
     * grows; the array is handed to the engine with a separate length instead
     * of being copied to trim it.
     *
     * [maxSeconds] is the second half of the length guard: a container may
     * report no duration at all, or one that is wrong, and it is the sample
     * count that decides how much memory the engine will need. Appending stops
     * as soon as the buffer would pass the limit, so a bad header cannot make
     * this allocate more than one file's worth of allowed audio.
     */
    private class PcmBuilder(
        durationUs: Long,
        var sampleRate: Int,
        var channels: Int,
        private val maxSeconds: Int,
    ) {
        private var data: ShortArray = ShortArray(initialCapacity(durationUs, sampleRate, channels))
        private var size = 0

        fun resize(rate: Int, channelCount: Int) {
            sampleRate = rate
            channels = channelCount
        }

        fun append(values: ShortArray) {
            reserve(size + values.size)
            values.copyInto(data, size)
            size += values.size
        }

        fun append(values: FloatArray) {
            reserve(size + values.size)
            for (value in values) {
                data[size++] = (value.coerceIn(-1f, 1f) * 32767f).toInt().toShort()
            }
        }

        fun finish(): Pcm {
            if (size == 0) throw AudioDecodeException(R.string.error_decode_no_samples)
            return Pcm(data, size, sampleRate, channels)
        }

        /** Samples this device may hold: the limit converted to the real layout. */
        private fun limitSamples(): Long = maxSeconds.toLong() * sampleRate * channels

        private fun reserve(capacity: Int) {
            val limit = limitSamples()
            if (capacity > limit) {
                // The container did not say how long this is; all that is known
                // is that it ran past the limit.
                throw AudioTooLongException(durationSec = 0, limitSec = maxSeconds)
            }
            if (capacity <= data.size) return
            var next = data.size.coerceAtLeast(1 shl 16)
            while (next < capacity) next *= 2
            data = data.copyOf(next)
        }

        private fun initialCapacity(durationUs: Long, rate: Int, channelCount: Int): Int {
            val limit = maxSeconds.toLong() * rate * channelCount
            val fallback = (1 shl 22).toLong()
            if (durationUs <= 0L || rate <= 0 || channelCount <= 0) {
                return fallback.coerceAtMost(limit).toInt()
            }
            val frames = durationUs / 1_000_000.0 * rate * 1.05
            return (frames * channelCount).toLong().coerceIn(1L shl 16, limit).toInt()
        }
    }
}
