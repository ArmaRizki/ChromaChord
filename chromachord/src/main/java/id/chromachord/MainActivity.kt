package id.chromachord

import android.graphics.Color
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.SideEffect
import id.chromachord.ui.ChromaChordApp
import id.chromachord.ui.ChromaChordTheme
import id.chromachord.ui.ThemeMode
import id.chromachord.ui.rememberSettingsState

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        setContent {
            val settings = rememberSettingsState()
            val systemDark = isSystemInDarkTheme()
            val useDark = when (settings.themeMode) {
                ThemeMode.SYSTEM -> systemDark
                ThemeMode.LIGHT -> false
                ThemeMode.DARK, ThemeMode.AMOLED -> true
            }
            val amoled = settings.themeMode == ThemeMode.AMOLED

            // The XML theme and the first `enableEdgeToEdge()` follow the
            // system. A forced Terang, Gelap or AMOLED mode can disagree with
            // it, so re-apply the bar styles whenever the effective theme
            // changes: otherwise light icons would sit on a light bar.
            SideEffect {
                enableEdgeToEdge(
                    statusBarStyle = SystemBarStyle.auto(
                        Color.TRANSPARENT,
                        Color.TRANSPARENT,
                    ) { useDark },
                    navigationBarStyle = SystemBarStyle.auto(
                        LIGHT_NAV_SCRIM.toInt(),
                        DARK_NAV_SCRIM.toInt(),
                    ) { useDark },
                )
            }

            ChromaChordTheme(darkTheme = useDark, amoled = amoled) {
                ChromaChordApp(settings)
            }
        }
    }

    private companion object {
        const val LIGHT_NAV_SCRIM = 0xE6FFFFFF
        const val DARK_NAV_SCRIM = 0x801B1B1B
    }
}
