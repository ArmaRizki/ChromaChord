package id.chromachord.ui

import java.util.Locale
import kotlin.math.roundToInt

/** `m:ss`, or `h:mm:ss` for very long files. */
fun formatTime(seconds: Double): String {
    if (!seconds.isFinite() || seconds <= 0.0) return "0:00"
    val total = seconds.toLong()
    val hours = total / 3600
    val minutes = (total % 3600) / 60
    val secs = total % 60
    return if (hours > 0) {
        "%d:%02d:%02d".format(hours, minutes, secs)
    } else {
        "%d:%02d".format(minutes, secs)
    }
}

/**
 * A chord's length as a bare number: `1,8`, or `12` above ten seconds.
 *
 * Under ten seconds the tenth matters, because that is where most chords sit
 * and 0,8 s versus 1,2 s changes how the chart reads. Above ten, a whole number
 * is all anyone needs. The unit is added by the caller from `chord_duration`,
 * so the text stays in `strings.xml`.
 */
fun formatSeconds(seconds: Double): String {
    if (!seconds.isFinite() || seconds <= 0.0) return "0"
    return if (seconds < 10.0) {
        // Locale-independent: the decimal comma is the app's house style, not
        // something the phone's language should change.
        String.format(Locale.US, "%.1f", seconds).replace('.', ',')
    } else {
        String.format(Locale.US, "%.0f", seconds)
    }
}

/**
 * A cache size in Indonesian notation: `0 B`, `512 B`, `12,4 KB`, `3,8 MB`.
 *
 * Below a kilobyte a whole number of bytes is clearer than a decimal; above
 * it one decimal is enough to tell a 3,8 MB cache from a 4,2 MB one, and
 * hundreds are rounded to whole units.
 */
fun formatBytes(bytes: Long): String {
    if (bytes <= 0L) return "0 B"
    if (bytes < 1024L) return "$bytes B"
    val units = arrayOf("KB", "MB", "GB", "TB")
    var value = bytes.toDouble() / 1024.0
    var unit = 0
    while (value >= 1024.0 && unit < units.lastIndex) {
        value /= 1024.0
        unit++
    }
    val formatted = if (value >= 100.0) {
        String.format(Locale.US, "%.0f", value)
    } else {
        String.format(Locale.US, "%.1f", value).replace('.', ',')
    }
    return "$formatted ${units[unit]}"
}

/**
 * A playback speed as a bare number: `1`, `0,75`, `1,25`.
 *
 * Trailing zeros are dropped, so normal speed reads as `1×` and not `1,00×`;
 * the `×` is added by the caller from `speed_multiplier`. Only two decimals are
 * ever printed, because that is as fine as [PlaybackParams.SPEEDS] goes.
 */
fun formatSpeed(speed: Float): String {
    if (!speed.isFinite() || speed <= 0f) return "1"
    val hundredths = (speed * 100f).roundToInt()
    val whole = hundredths / 100
    val rest = hundredths % 100
    return when {
        rest == 0 -> whole.toString()
        rest % 10 == 0 -> "$whole,${rest / 10}"
        else -> "$whole,${rest.toString().padStart(2, '0')}"
    }
}
