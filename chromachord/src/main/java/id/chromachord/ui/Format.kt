package id.chromachord.ui

import java.util.Locale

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
