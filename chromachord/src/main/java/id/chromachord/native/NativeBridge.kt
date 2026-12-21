package id.chromachord.native

/** Receives coarse analysis progress from the native pipeline. */
fun interface AnalysisProgressCallback {
    /**
     * @param stage one of [NativeBridge.STAGE_*].
     * @param fraction progress within that stage, from 0 to 1.
     */
    fun onProgress(stage: Int, fraction: Float)
}

/**
 * The only bridge to the Rust engine.
 *
 * Everything heavy — decoding the model, the CQT and the inference — happens
 * behind these four calls. The analysis call can report which stage it is in
 * and how far through that stage it is; the engine itself never crosses back.
 */
object NativeBridge {
    init {
        System.loadLibrary("ct_jni")
    }

    // These values mirror `ProgressStage` in ct-engine. They are part of the
    // JNI contract, so changing one means changing both sides together.
    const val STAGE_READING = 0
    const val STAGE_TUNING = 1
    const val STAGE_NOTES = 2
    const val STAGE_CHORDS = 3
    const val STAGE_FINISHING = 4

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
        progress: AnalysisProgressCallback?,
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
