package id.chromachord.ui

import android.content.Context
import android.content.SharedPreferences
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import id.chromachord.audio.TunerNotes
import kotlin.math.roundToInt

/** How the app picks its colours. AMOLED is always dark, over pure black. */
enum class ThemeMode(val key: String) {
    SYSTEM("system"),
    LIGHT("light"),
    DARK("dark"),
    AMOLED("amoled"),
    ;

    companion object {
        fun fromKey(key: String?): ThemeMode = entries.firstOrNull { it.key == key } ?: SYSTEM
    }
}

/** When the screen is kept awake: never, only while audio runs, or on the song screen. */
enum class KeepAwakeMode(val key: String) {
    SONG_SCREEN("song"),
    PLAYING("playing"),
    OFF("off"),
    ;

    companion object {
        fun fromKey(key: String?): KeepAwakeMode = entries.firstOrNull { it.key == key } ?: SONG_SCREEN
    }
}

/**
 * App-wide preferences, persisted in private SharedPreferences.
 *
 * The properties are Compose state, so flipping a switch in the settings sheet
 * updates the theme, the song screen and the library in the same frame. Only a
 * handful of booleans and short keys live here; song data stays in [SongStore].
 */
class SettingsState(context: Context) {
    private val prefs: SharedPreferences =
        context.applicationContext.getSharedPreferences("chromachord_settings", Context.MODE_PRIVATE)

    var themeMode by mutableStateOf(
        ThemeMode.fromKey(prefs.getString(KEY_THEME, null)),
    )
        private set

    var keepAwakeMode by mutableStateOf(
        KeepAwakeMode.fromKey(prefs.getString(KEY_KEEP_AWAKE, null)),
    )
        private set

    var resumePosition by mutableStateOf(prefs.getBoolean(KEY_RESUME_POSITION, true))
        private set

    var defaultSimplify by mutableStateOf(prefs.getBoolean(KEY_DEFAULT_SIMPLIFY, false))
        private set

    var defaultOnBass by mutableStateOf(prefs.getBoolean(KEY_DEFAULT_ON_BASS, true))
        private set

    var tunerA4Hz by mutableStateOf(
        prefs.getInt(KEY_TUNER_A4_HZ, TunerNotes.DEFAULT_REFERENCE_HZ.roundToInt())
            .coerceIn(
                TunerNotes.MIN_REFERENCE_HZ.roundToInt(),
                TunerNotes.MAX_REFERENCE_HZ.roundToInt(),
            ),
    )
        private set

    fun updateThemeMode(value: ThemeMode) {
        themeMode = value
        prefs.edit().putString(KEY_THEME, value.key).apply()
    }

    fun updateKeepAwakeMode(value: KeepAwakeMode) {
        keepAwakeMode = value
        prefs.edit().putString(KEY_KEEP_AWAKE, value.key).apply()
    }

    fun updateResumePosition(value: Boolean) {
        resumePosition = value
        prefs.edit().putBoolean(KEY_RESUME_POSITION, value).apply()
    }

    fun updateDefaultSimplify(value: Boolean) {
        defaultSimplify = value
        prefs.edit().putBoolean(KEY_DEFAULT_SIMPLIFY, value).apply()
    }

    fun updateDefaultOnBass(value: Boolean) {
        defaultOnBass = value
        prefs.edit().putBoolean(KEY_DEFAULT_ON_BASS, value).apply()
    }

    fun updateTunerA4Hz(value: Int) {
        val clamped = value.coerceIn(
            TunerNotes.MIN_REFERENCE_HZ.roundToInt(),
            TunerNotes.MAX_REFERENCE_HZ.roundToInt(),
        )
        tunerA4Hz = clamped
        prefs.edit().putInt(KEY_TUNER_A4_HZ, clamped).apply()
    }

    private companion object {
        const val KEY_THEME = "theme_mode"
        const val KEY_KEEP_AWAKE = "keep_awake_mode"
        const val KEY_RESUME_POSITION = "resume_position"
        const val KEY_DEFAULT_SIMPLIFY = "default_simplify"
        const val KEY_DEFAULT_ON_BASS = "default_on_bass"
        const val KEY_TUNER_A4_HZ = "tuner_a4_hz"
    }
}

@Composable
fun rememberSettingsState(): SettingsState {
    val context = LocalContext.current
    return remember { SettingsState(context) }
}
