package id.chromachord.ui

import androidx.activity.compose.BackHandler
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import id.chromachord.data.SongStore

/**
 * Four screens, no navigation library: the library, one song, settings, and
 * the microphone tuner.
 *
 * `songId == 0` is the library. The id and the flags survive configuration
 * changes, so rotating the phone does not throw away a running analysis.
 */
@Composable
fun ChromaChordApp(settings: SettingsState) {
    val context = LocalContext.current
    val store = remember { SongStore(context) }
    var songId by rememberSaveable { mutableLongStateOf(0L) }
    var showSettings by rememberSaveable { mutableStateOf(false) }
    var showTuner by rememberSaveable { mutableStateOf(false) }

    when {
        showTuner -> {
            BackHandler { showTuner = false }
            TunerScreen(
                instrument = settings.tunerInstrument,
                onBack = { showTuner = false },
            )
        }

        showSettings -> {
            BackHandler { showSettings = false }
            SettingsScreen(
                store = store,
                settings = settings,
                onBack = { showSettings = false },
            )
        }

        songId == 0L -> LibraryScreen(
            store = store,
            onOpen = { songId = it },
            onOpenSettings = { showSettings = true },
            onOpenTuner = { showTuner = true },
        )

        else -> {
            BackHandler { songId = 0L }
            SongScreen(
                store = store,
                settings = settings,
                songId = songId,
                onBack = { songId = 0L },
            )
        }
    }
}
