package id.chromachord.native

/**
 * The only bridge to the Rust engine.
 *
 * Everything heavy — decoding the model, the CQT and the inference — happens
 * behind these four calls. The app never sees a pipeline stage.
 */
object NativeBridge {
    init {
        System.loadLibrary("ct_jni")
    }

    /** Load the model, dictionary and CQT plans from [assetDir]. */
    external fun init(assetDir: String): String

    /**
     * Analyse interleaved 16-bit PCM. Only the first [sampleCount] values are
     * read, which lets the decoder hand over a buffer with spare capacity.
     */
    external fun analyzePcm16(
        samples: ShortArray,
        sampleCount: Int,
        sampleRate: Int,
        channels: Int,
    ): String

    /** Apply the display controls to a cached report and return new JSON. */
    external fun arrange(
        reportJson: String,
        transpose: Int,
        capo: Int,
        simplify: Boolean,
        onBass: Boolean,
        diagrams: Boolean,
    ): String

    external fun version(): String
}
