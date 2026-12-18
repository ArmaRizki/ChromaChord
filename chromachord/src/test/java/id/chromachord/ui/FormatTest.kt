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

    @Test
    fun `a chord length keeps a decimal under ten seconds`() {
        assertEquals("0,8", formatSeconds(0.8))
        assertEquals("1,0", formatSeconds(1.0))
        assertEquals("9,9", formatSeconds(9.94))
        // The comma is house style, so a locale that would use a dot does not
        // change it.
        Locale.setDefault(Locale.GERMANY)
        assertEquals("2,5", formatSeconds(2.5))
    }

    @Test
    fun `a chord length above ten seconds is whole`() {
        assertEquals("12", formatSeconds(11.6))
        assertEquals("120", formatSeconds(120.0))
    }

    @Test
    fun `a chord with no length reads as zero`() {
        assertEquals("0", formatSeconds(0.0))
        assertEquals("0", formatSeconds(-1.0))
        assertEquals("0", formatSeconds(Double.NaN))
    }

    @Test
    fun `a speed keeps only the decimals it needs`() {
        assertEquals("1", formatSpeed(1f))
        assertEquals("0,5", formatSpeed(0.5f))
        assertEquals("0,75", formatSpeed(0.75f))
        assertEquals("1,25", formatSpeed(1.25f))
        assertEquals("1,5", formatSpeed(1.5f))
    }

    @Test
    fun `a custom speed keeps two decimals at most`() {
        assertEquals("0,25", formatSpeed(0.25f))
        assertEquals("0,85", formatSpeed(0.85f))
        assertEquals("1,35", formatSpeed(1.35f))
        assertEquals("2", formatSpeed(2f))
    }

    @Test
    fun `a speed uses the house comma whatever the phone's language`() {
        Locale.setDefault(Locale.GERMANY)
        assertEquals("0,75", formatSpeed(0.75f))
        Locale.setDefault(Locale.US)
        assertEquals("0,75", formatSpeed(0.75f))
    }

    @Test
    fun `an impossible speed reads as normal`() {
        assertEquals("1", formatSpeed(0f))
        assertEquals("1", formatSpeed(-1f))
        assertEquals("1", formatSpeed(Float.NaN))
    }

    @Test
    fun `a cache size uses Indonesian units and comma`() {
        assertEquals("0 B", formatBytes(0))
        assertEquals("0 B", formatBytes(-5))
        assertEquals("512 B", formatBytes(512))
        assertEquals("1,0 KB", formatBytes(1024))
        assertEquals("12,4 KB", formatBytes(12_700))
        assertEquals("3,8 MB", formatBytes(3_984_588))
        assertEquals("125 MB", formatBytes(131_072_000))
        Locale.setDefault(Locale.GERMANY)
        assertEquals("1,5 MB", formatBytes(1_572_864))
    }
}
