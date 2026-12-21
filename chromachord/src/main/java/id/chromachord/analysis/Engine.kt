package id.chromachord.analysis

import android.content.Context
import id.chromachord.data.AssetInstaller
import id.chromachord.native.AnalysisProgressCallback
import id.chromachord.native.NativeBridge

/**
 * Process-wide access to the Rust engine.
 *
 * The model is loaded once, on the first analysis. Arrangement never touches
 * it, so moving the transpose or capo controls costs microseconds.
 */
object Engine {
    @Volatile
    private var initialized = false

    @Synchronized
    fun ensure(context: Context) {
        if (initialized) return
        val dir = AssetInstaller.ensure(context)
        NativeBridge.init(dir.absolutePath)
        initialized = true
    }

    fun analyze(
        context: Context,
        samples: ShortArray,
        count: Int,
        sampleRate: Int,
        channels: Int,
        onProgress: ((stage: Int, fraction: Float) -> Unit)? = null,
    ): String {
        ensure(context)
        val callback = onProgress?.let { report ->
            AnalysisProgressCallback { stage, fraction -> report(stage, fraction) }
        }
        return NativeBridge.analyzePcm16(samples, count, sampleRate, channels, callback)
    }

    fun arrange(
        reportJson: String,
        transpose: Int,
        capo: Int,
        simplify: Boolean,
        onBass: Boolean,
    ): String = NativeBridge.arrange(reportJson, transpose, capo, simplify, onBass, true)

    fun version(): String = NativeBridge.version()
}
