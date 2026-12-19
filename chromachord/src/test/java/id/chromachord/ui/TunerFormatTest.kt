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
}
