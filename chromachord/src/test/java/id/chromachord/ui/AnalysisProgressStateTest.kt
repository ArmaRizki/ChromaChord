package id.chromachord.ui

import id.chromachord.native.NativeBridge
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class AnalysisProgressStateTest {
    private fun state() = AnalysisProgressState(CoroutineScope(Job()))

    @Test
    fun `stages map to their expected percentage ranges`() {
        val state = state()
        state.onDecode(0f)
        assertEquals(AnalysisProgress(0, AnalysisStage.READING), state.progress.value)
        state.onDecode(1f)
        assertEquals(AnalysisProgress(8, AnalysisStage.READING), state.progress.value)

        state.onNative(NativeBridge.STAGE_TUNING, 1f)
        assertEquals(AnalysisProgress(11, AnalysisStage.TUNING), state.progress.value)

        state.onNative(NativeBridge.STAGE_NOTES, 1f)
        assertEquals(AnalysisProgress(22, AnalysisStage.NOTES), state.progress.value)

        state.onNative(NativeBridge.STAGE_CHORDS, 1f)
        assertEquals(AnalysisProgress(96, AnalysisStage.CHORDS), state.progress.value)

        state.onNative(NativeBridge.STAGE_FINISHING, 1f)
        assertEquals(AnalysisProgress(99, AnalysisStage.FINISHING), state.progress.value)
        state.finish()
        assertEquals(100, state.progress.value.percent)
        state.stop()
    }

    @Test
    fun `percentage never moves backwards`() {
        val state = state()
        val seen = mutableListOf<Int>()
        fun record() {
            seen += state.progress.value.percent
        }

        state.onDecode(0.5f)
        record()
        state.onNative(NativeBridge.STAGE_READING, 0f)
        record()
        state.onNative(NativeBridge.STAGE_TUNING, 1f)
        record()
        state.onNative(NativeBridge.STAGE_TUNING, 0f)
        record()
        state.onNative(NativeBridge.STAGE_NOTES, 1f)
        record()
        state.onNative(NativeBridge.STAGE_FINISHING, 1f)
        record()
        // Late callbacks from an earlier stage must not rewind the bar or
        // relabel the stage.
        state.onNative(NativeBridge.STAGE_CHORDS, 0.5f)
        record()
        state.finish()
        record()

        assertEquals(seen.sorted(), seen)
        assertEquals(100, seen.last())
        assertEquals(AnalysisStage.FINISHING, state.progress.value.stage)
        state.stop()
    }

    @Test
    fun `non-finite fractions are ignored safely`() {
        val state = state()
        state.onDecode(Float.NaN)
        assertEquals(0, state.progress.value.percent)
        state.onNative(NativeBridge.STAGE_NOTES, Float.POSITIVE_INFINITY)
        assertTrue(state.progress.value.percent in 0..100)
        state.stop()
    }
}
