package id.chromachord.ui

import android.os.Build
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext

private val Amber = Color(0xFF9A5B12)
private val AmberDark = Color(0xFFF2B76A)

@Composable
fun ChromaChordTheme(
    darkTheme: Boolean = isSystemInDarkTheme(),
    amoled: Boolean = false,
    content: @Composable () -> Unit,
) {
    val context = LocalContext.current
    val base = when {
        Build.VERSION.SDK_INT >= Build.VERSION_CODES.S ->
            if (darkTheme) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)

        darkTheme -> darkColorScheme(primary = AmberDark)
        else -> lightColorScheme(primary = Amber)
    }
    // AMOLED keeps the dynamic accent colours but puts every surface on or
    // near pure black, so an OLED panel switches those pixels off. The base
    // scheme already is the dark one; only the surfaces need overriding.
    val colors = if (amoled) {
        base.copy(
            background = Color(0xFF000000),
            surface = Color(0xFF000000),
            surfaceDim = Color(0xFF000000),
            surfaceBright = Color(0xFF222226),
            surfaceContainerLowest = Color(0xFF000000),
            surfaceContainerLow = Color(0xFF08080A),
            surfaceContainer = Color(0xFF0D0D10),
            surfaceContainerHigh = Color(0xFF141418),
            surfaceContainerHighest = Color(0xFF1B1B20),
            surfaceVariant = Color(0xFF1C1C21),
        )
    } else {
        base
    }
    MaterialTheme(colorScheme = colors, content = content)
}
