package id.chromachord.analysis

import android.app.ActivityManager
import android.content.Context

/**
 * Physical RAM of this device, the input to [AudioBudget].
 *
 * `ActivityManager.MemoryInfo.totalMem` is the kernel's `MemTotal`, not the
 * heap limit: the analysis spends native memory (ONNX activations), which no
 * `largeHeap` request would raise. Kept apart from [AudioBudget] so the budget
 * arithmetic stays free of Android types and can be unit tested on the JVM.
 */
fun deviceTotalRamBytes(context: Context): Long {
    val manager = context.getSystemService(Context.ACTIVITY_SERVICE) as? ActivityManager
        ?: return 0L
    val info = ActivityManager.MemoryInfo()
    manager.getMemoryInfo(info)
    return info.totalMem
}
