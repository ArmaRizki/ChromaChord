package id.chromachord.ui

import androidx.activity.compose.BackHandler
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import id.chromachord.data.SongStore

/**
 * Two screens, no navigation library: the library, and one song.
 *
 * `songId == 0` is the library. The id survives configuration changes, so
 * rotating the phone does not throw away a running analysis.
 */
@Composable
fun ChromaChordApp(settings: SettingsState) {
    val context = LocalContext.current
    val store = remember { SongStore(context) }
    var songId by rememberSaveable { mutableLongStateOf(0L) }

    if (songId == 0L) {
        LibraryScreen(store = store, settings = settings, onOpen = { songId = it })
    } else {
        BackHandler { songId = 0L }
        SongScreen(
            store = store,
            settings = settings,
            songId = songId,
            onBack = { songId = 0L },
        )
    }
}
