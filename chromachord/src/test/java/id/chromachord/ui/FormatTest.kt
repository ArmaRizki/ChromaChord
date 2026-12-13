package id.chromachord.ui

import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test
import java.util.Locale

class FormatTest {

    private lateinit var previous: Locale

    @Before
    fun pinLocale() {
        // `String.format` follows the default locale; the app's own formatting
        // is deliberately locale-independent (digits, not translated words).
        previous = Locale.getDefault()
        Locale.setDefault(Locale.US)
    }

    @After
    fun restoreLocale() {
        Locale.setDefault(previous)
    }

    @Test
    fun `short times are minutes and seconds`() {
        assertEquals("0:00", formatTime(0.0))
        assertEquals("0:01", formatTime(1.0))
        assertEquals("0:59", formatTime(59.9))
        assertEquals("1:00", formatTime(60.0))
        assertEquals("4:04", formatTime(244.0))
    }

    @Test
    fun `long times gain an hours field`() {
        assertEquals("1:00:00", formatTime(3600.0))
        assertEquals("1:01:05", formatTime(3665.0))
    }

    @Test
    fun `a playhead that has not started reads as zero`() {
        assertEquals("0:00", formatTime(-3.0))
        assertEquals("0:00", formatTime(Double.NaN))
        assertEquals("0:00", formatTime(Double.POSITIVE_INFINITY))
    }

    @Test
    fun `fractions of a second are truncated, not rounded`() {
        // Rounding up would make the last second of a song appear one second
        // longer than it is.
        assertEquals("0:59", formatTime(59.99))
    }
}
