package id.chromachord.data

import android.content.Context
import java.io.File

/**
 * Copies the model, dictionary and CQT plans out of the APK on first launch.
 *
 * They are read from files rather than assets because the ONNX runtime and the
 * plan loader both want paths. The extraction is versioned: bump [VERSION]
 * whenever the bundled assets change.
 */
object AssetInstaller {
    private const val VERSION = 1

    @Volatile
    private var installed: File? = null

    @Synchronized
    fun ensure(context: Context): File {
        installed?.let { if (isComplete(it)) return it }

        val dir = File(context.filesDir, "engine")
        val marker = File(dir, "asset-version")
        if (marker.isFile && marker.readText().trim() == VERSION.toString() && isComplete(dir)) {
            installed = dir
            return dir
        }

        dir.mkdirs()
        copy(context, "lv_chordia.onnx", File(dir, "lv_chordia.onnx"))
        copy(context, "chords.json", File(dir, "chords.json"))

        val dsp = File(dir, "dsp")
        dsp.mkdirs()
        val plans = context.assets.list("dsp").orEmpty()
        require(plans.isNotEmpty()) { "CQT plans are missing from the APK assets" }
        for (name in plans) {
            copy(context, "dsp/$name", File(dsp, name))
        }

        marker.writeText(VERSION.toString())
        installed = dir
        return dir
    }

    private fun isComplete(dir: File): Boolean =
        File(dir, "lv_chordia.onnx").length() > 0 &&
            File(dir, "chords.json").length() > 0 &&
            File(dir, "dsp").isDirectory

    private fun copy(context: Context, asset: String, target: File) {
        if (target.isFile && target.length() > 0) return
        context.assets.open(asset).use { input ->
            target.outputStream().use { output ->
                input.copyTo(output, 1 shl 16)
            }
        }
    }
}
