package id.chromachord.ui

import androidx.annotation.StringRes
import id.chromachord.R
import id.chromachord.native.NativeBridge
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlin.math.exp
import kotlin.math.roundToInt

/** The stage named under the analysis progress bar. */
enum class AnalysisStage(@StringRes val labelRes: Int) {
    READING(R.string.analyzing_stage_reading),
    TUNING(R.string.analyzing_stage_tuning),
    NOTES(R.string.analyzing_stage_notes),
    CHORDS(R.string.analyzing_stage_chords),
    FINISHING(R.string.analyzing_stage_finishing),
}

/** What the analysis screen draws: a percentage and the current stage. */
data class AnalysisProgress(
    val percent: Int,
    val stage: AnalysisStage,
)

/**
 * Maps the engine's real stage fractions onto one monotonic percentage.
 *
 * The ONNX model is a single blocking call with no internal progress hook. Its
 * stage gets a smooth time-based estimate so the bar keeps moving, while the
 * other stages follow work that actually completed. Percent never goes back:
 * a late callback, or a slower-than-expected model, can hold the bar but not
 * rewind it.
 */
class AnalysisProgressState(private val scope: CoroutineScope) {
    private val _progress = MutableStateFlow(AnalysisProgress(0, AnalysisStage.READING))
    val progress: StateFlow<AnalysisProgress> = _progress.asStateFlow()

    private val lock = Any()
    private var bestPercent = 0
    private var inference: Job? = null
    private var tickerGeneration = 0
    private var audioDurationSec = 0.0

    fun reset() {
        stopTicker()
        synchronized(lock) {
            bestPercent = 0
            audioDurationSec = 0.0
            _progress.value = AnalysisProgress(0, AnalysisStage.READING)
        }
    }

    fun setAudioDuration(seconds: Double) {
        synchronized(lock) {
            audioDurationSec = if (seconds.isFinite() && seconds > 0.0) seconds else 0.0
        }
    }

    fun onDecode(fraction: Float) {
        report(AnalysisStage.READING, fraction)
    }

    /** Called from the native analysis thread. */
    fun onNative(stage: Int, fraction: Float) {
        when (stage) {
            NativeBridge.STAGE_READING -> report(AnalysisStage.READING, fraction)

            NativeBridge.STAGE_TUNING -> report(AnalysisStage.TUNING, fraction)

            NativeBridge.STAGE_NOTES -> report(AnalysisStage.NOTES, fraction)

            NativeBridge.STAGE_CHORDS -> {
                if (fraction >= 0.999f) {
                    stopTicker()
                    report(AnalysisStage.CHORDS, 1f)
                } else {
                    report(AnalysisStage.CHORDS, fraction)
                    startTicker()
                }
            }

            NativeBridge.STAGE_FINISHING -> {
                stopTicker()
                report(AnalysisStage.FINISHING, fraction)
            }
        }
    }

    fun finish() {
        stopTicker()
        synchronized(lock) {
            bestPercent = 100
            _progress.value = AnalysisProgress(100, AnalysisStage.FINISHING)
        }
    }

    fun stop() {
        stopTicker()
    }

    private fun report(stage: AnalysisStage, fraction: Float) {
        val clamped = if (fraction.isFinite()) fraction.coerceIn(0f, 1f) else 0f
        val range = rangeFor(stage)
        val percent = ((range.start + (range.endInclusive - range.start) * clamped) * 100f)
            .roundToInt()
            .coerceIn(0, 100)
        synchronized(lock) {
            val current = _progress.value
            // A ticker started for inference can race the native "finished"
            // callback. Never let an older stage overwrite a newer one.
            if (stage.ordinal < current.stage.ordinal) return
            val shown = maxOf(bestPercent, percent)
            if (shown == current.percent && stage == current.stage) return
            bestPercent = shown
            _progress.value = AnalysisProgress(shown, stage)
        }
    }

    private fun startTicker() {
        synchronized(lock) {
            if (inference?.isActive == true) return
            if (_progress.value.stage.ordinal > AnalysisStage.CHORDS.ordinal) return
            val token = ++tickerGeneration
            // The model is about 0.2 s of inference per second of audio on the
            // phones this app targets. It is only a shape for the bar; the
            // real completion still comes from the native callback.
            val expected = (audioDurationSec * 0.2).coerceIn(1.2, 180.0)
            inference = scope.launch {
                val started = System.nanoTime()
                while (isActive) {
                    if (!synchronized(lock) { token == tickerGeneration }) return@launch
                    val elapsed = (System.nanoTime() - started) / 1_000_000_000.0
                    val fraction = (1.0 - exp(-elapsed / expected)).toFloat()
                        .coerceIn(0f, 0.985f)
                    report(AnalysisStage.CHORDS, fraction)
                    delay(100)
                }
            }
        }
    }

    private fun stopTicker() {
        synchronized(lock) {
            tickerGeneration++
            inference?.cancel()
            inference = null
        }
    }

    private fun rangeFor(stage: AnalysisStage): ClosedFloatingPointRange<Float> =
        when (stage) {
            AnalysisStage.READING -> 0.00f..0.08f
            AnalysisStage.TUNING -> 0.08f..0.11f
            AnalysisStage.NOTES -> 0.11f..0.22f
            AnalysisStage.CHORDS -> 0.22f..0.96f
            // Stays below 100: only finish() after the report is saved reaches
            // the end of the bar.
            AnalysisStage.FINISHING -> 0.96f..0.99f
        }
}
