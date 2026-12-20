package id.chromachord.audio

import kotlin.math.abs
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class TunerLevelTest {
    @Test
    fun rmsConvertsToDbfsRelativeToFullScale() {
        val halfScaleSquare = ShortArray(1024) { index ->
            if (index % 2 == 0) 16384 else -16384
        }
        // RMS = 0.5 full scale -> 20 * log10(0.5) = −6.02 dBFS.
        assertEquals(-6.0206, TunerLevel.levelDb(halfScaleSquare), 0.01)

        val quarterScaleSquare = ShortArray(1024) { index ->
            if (index % 2 == 0) 8192 else -8192
        }
        assertEquals(-12.0412, TunerLevel.levelDb(quarterScaleSquare), 0.01)
    }

    @Test
    fun silenceDcAndEmptyBuffersSitAtTheFloor() {
        assertEquals(TunerLevel.FLOOR_DB, TunerLevel.levelDb(ShortArray(1024)), 0.0)
        assertEquals(TunerLevel.FLOOR_DB, TunerLevel.levelDb(ShortArray(1024) { 8000 }), 0.0)
        assertEquals(TunerLevel.FLOOR_DB, TunerLevel.levelDb(ShortArray(0)), 0.0)
        assertEquals(TunerLevel.FLOOR_DB, TunerLevel.levelDb(ShortArray(1024) { 1 }), 0.0)
    }

    @Test
    fun levelIsClampedBetweenFloorAndZeroDbfs() {
        val fullScale = ShortArray(1024) { index ->
            if (index % 2 == 0) Short.MAX_VALUE else Short.MIN_VALUE
        }
        val loud = TunerLevel.levelDb(fullScale)
        assertTrue("expected near 0 dBFS, got $loud", loud >= -0.01 && loud <= 0.0)
        assertTrue(TunerLevel.levelDb(ShortArray(0)) >= TunerLevel.FLOOR_DB)
    }

    @Test
    fun smoothingUsesFastAttackAndSlowRelease() {
        val attacked = TunerLevel.smoothLevel(TunerLevel.FLOOR_DB, -24.0)
        assertTrue("attack should move most of the way in one frame", attacked > -40.0)
        assertTrue(attacked < -24.0)

        // −20 to −60 is a release: it drops by at most 1.5 dB per frame.
        assertEquals(-21.5, TunerLevel.smoothLevel(-20.0, -60.0), 1e-9)
        assertEquals(-60.0, TunerLevel.smoothLevel(-60.0, -60.0), 1e-9)
        assertEquals(-24.0, TunerLevel.smoothLevel(-24.0, -24.0), 1e-9)
        assertEquals(TunerLevel.FLOOR_DB, TunerLevel.smoothLevel(Double.NaN, Double.NaN), 0.0)
    }

    @Test
    fun segmentsMapTheSixtyDbRangeOntoTwentyBars() {
        assertEquals(0, TunerLevel.segmentCount(null))
        assertEquals(0, TunerLevel.segmentCount(Double.NaN))
        assertEquals(0, TunerLevel.segmentCount(TunerLevel.FLOOR_DB))
        assertEquals(0, TunerLevel.segmentCount(-80.0))
        assertEquals(1, TunerLevel.segmentCount(-59.0))
        assertEquals(10, TunerLevel.segmentCount(-30.0))
        assertEquals(12, TunerLevel.segmentCount(-24.0))
        assertEquals(15, TunerLevel.segmentCount(-16.0))
        assertEquals(20, TunerLevel.segmentCount(0.0))
        assertEquals(20, TunerLevel.segmentCount(6.0))

        assertEquals(5, TunerLevel.segmentCount(-30.0, 10))
        assertEquals(0, TunerLevel.segmentCount(-30.0, 0))
    }
}
