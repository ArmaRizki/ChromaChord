package id.chromachord.ui

import org.junit.Assert.assertEquals
import org.junit.Test

class TunerFormatTest {
    @Test
    fun frequencyUsesOneDecimalWithDot() {
        assertEquals("440.0", formatFrequency(440.0))
        assertEquals("82.4", formatFrequency(82.4069))
        assertEquals("\u2014", formatFrequency(Double.NaN))
        assertEquals("\u2014", formatFrequency(0.0))
    }

    @Test
    fun centsShowsSignAndWholeNumber() {
        assertEquals("0", formatCents(0.0))
        assertEquals("0", formatCents(-0.4))
        assertEquals("0", formatCents(0.4))
        assertEquals("+2", formatCents(2.4))
        assertEquals("+17", formatCents(16.6))
        assertEquals("\u221217", formatCents(-17.2))
        assertEquals("\u221250", formatCents(-50.0))
    }

    @Test
    fun levelShowsWholeDecibelsWithMinusSign() {
        assertEquals("\u221224 dB", formatLevelDb(-24.2))
        assertEquals("\u221224 dB", formatLevelDb(-23.6))
        assertEquals("\u22121 dB", formatLevelDb(-0.6))
        assertEquals("0 dB", formatLevelDb(0.0))
        assertEquals("0 dB", formatLevelDb(-0.2))
        assertEquals("\u221260 dB", formatLevelDb(-59.6))
    }

    @Test
    fun levelAtOrBelowFloorShowsInfinity() {
        assertEquals("\u2212\u221e dB", formatLevelDb(-60.0))
        assertEquals("\u2212\u221e dB", formatLevelDb(-80.0))
        assertEquals("\u2212\u221e dB", formatLevelDb(Double.NaN))
        assertEquals("\u2212\u221e dB", formatLevelDb(Double.NEGATIVE_INFINITY))
    }
}
