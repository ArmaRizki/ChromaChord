package id.chromachord.ui

import android.os.Build
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import id.chromachord.R
import id.chromachord.audio.TunerNotes
import id.chromachord.data.AnalysisCacheStats
import id.chromachord.data.SongStore
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * Full-page settings: theme, keep-awake, resume, default chord display, cache
 * and the About/Licenses entry.
 *
 * Every control writes straight to [SettingsState] (or, for the cache, to
 * [SongStore]); there is no Apply button because there is nothing to apply.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun SettingsScreen(
    store: SongStore,
    settings: SettingsState,
    onBack: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var stats by remember { mutableStateOf<AnalysisCacheStats?>(null) }
    var confirmClear by remember { mutableStateOf(false) }
    var clearing by remember { mutableStateOf(false) }
    var showLicenses by rememberSaveable { mutableStateOf(false) }

    LaunchedEffect(Unit) {
        stats = withContext(Dispatchers.IO) { store.analysisCacheStats() }
    }

    val version = remember(context) {
        runCatching {
            val pm = context.packageManager
            val name = context.packageName
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                pm.getPackageInfo(name, android.content.pm.PackageManager.PackageInfoFlags.of(0)).versionName
            } else {
                @Suppress("DEPRECATION")
                pm.getPackageInfo(name, 0).versionName
            }
        }.getOrNull().orEmpty().ifBlank { "?" }
    }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(stringResource(R.string.settings_title)) },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(
                            Icons.AutoMirrored.Filled.ArrowBack,
                            contentDescription = stringResource(R.string.cd_back),
                        )
                    }
                },
                colors = TopAppBarDefaults.topAppBarColors(
                    containerColor = MaterialTheme.colorScheme.surface,
                ),
            )
        },
    ) { padding ->
        Column(
            Modifier
                .fillMaxSize()
                .padding(padding)
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp)
                .padding(bottom = 32.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            // Theme
            SectionTitle(R.string.settings_theme_title)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                for (mode in ThemeMode.entries) {
                    FilterChip(
                        selected = settings.themeMode == mode,
                        onClick = { settings.updateThemeMode(mode) },
                        label = { Text(stringResource(mode.labelRes())) },
                    )
                }
            }
            Hint(stringResource(R.string.theme_hint))

            HorizontalDivider(Modifier.padding(vertical = 4.dp))

            // Keep screen awake
            SectionTitle(R.string.settings_keep_awake_title)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                for (mode in KeepAwakeMode.entries) {
                    FilterChip(
                        selected = settings.keepAwakeMode == mode,
                        onClick = { settings.updateKeepAwakeMode(mode) },
                        label = { Text(stringResource(mode.labelRes())) },
                    )
                }
            }
            Hint(
                stringResource(
                    when (settings.keepAwakeMode) {
                        KeepAwakeMode.SONG_SCREEN -> R.string.keep_awake_hint_song
                        KeepAwakeMode.PLAYING -> R.string.keep_awake_hint_playing
                        KeepAwakeMode.OFF -> R.string.keep_awake_hint_off
                    },
                ),
            )

            Spacer(Modifier.height(4.dp))
            ToggleRow(
                title = stringResource(R.string.settings_resume_title),
                subtitle = stringResource(R.string.settings_resume_subtitle),
                checked = settings.resumePosition,
                onCheckedChange = { checked ->
                    settings.updateResumePosition(checked)
                    if (!checked) {
                        // Turning the feature off forgets every saved spot, so
                        // turning it back on later does not resurrect old ones.
                        scope.launch {
                            withContext(Dispatchers.IO) { store.clearAllPositions() }
                        }
                    }
                },
            )

            HorizontalDivider(Modifier.padding(vertical = 4.dp))

            // Default chord display
            SectionTitle(R.string.settings_defaults_title)
            ToggleRow(
                title = stringResource(R.string.simplify_title),
                subtitle = stringResource(R.string.simplify_subtitle),
                checked = settings.defaultSimplify,
                onCheckedChange = { settings.updateDefaultSimplify(it) },
            )
            ToggleRow(
                title = stringResource(R.string.onbass_title),
                subtitle = stringResource(R.string.onbass_subtitle),
                checked = settings.defaultOnBass,
                onCheckedChange = { settings.updateDefaultOnBass(it) },
            )

            HorizontalDivider(Modifier.padding(vertical = 4.dp))

            // Tuner reference pitch
            SectionTitle(R.string.settings_tuner_title)
            Text(
                stringResource(R.string.tuner_a4_reference, settings.tunerA4Hz),
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.SemiBold,
            )
            Slider(
                value = settings.tunerA4Hz.toFloat(),
                onValueChange = { settings.updateTunerA4Hz(it.roundToInt()) },
                valueRange = TunerNotes.MIN_REFERENCE_HZ.toFloat()..
                    TunerNotes.MAX_REFERENCE_HZ.toFloat(),
                // Every whole hertz from 400 to 480: 81 positions, 79 steps between them.
                steps = (TunerNotes.MAX_REFERENCE_HZ - TunerNotes.MIN_REFERENCE_HZ).toInt() - 1,
                modifier = Modifier.fillMaxWidth(),
            )
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    stringResource(R.string.settings_tuner_a4_min),
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Text(
                    stringResource(R.string.settings_tuner_a4_max),
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            Hint(stringResource(R.string.settings_tuner_hint))
            OutlinedButton(
                onClick = {
                    settings.updateTunerA4Hz(TunerNotes.DEFAULT_REFERENCE_HZ.roundToInt())
                },
                enabled = settings.tunerA4Hz != TunerNotes.DEFAULT_REFERENCE_HZ.roundToInt(),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(stringResource(R.string.settings_tuner_reset))
            }

            HorizontalDivider(Modifier.padding(vertical = 4.dp))

            // Data / cache
            SectionTitle(R.string.settings_data_title)
            Text(stringResource(R.string.settings_cache_title), style = MaterialTheme.typography.titleSmall)
            Text(
                when {
                    stats == null -> stringResource(R.string.settings_cache_loading)
                    stats!!.libraryCount == 0 -> stringResource(R.string.settings_cache_empty)
                    stats!!.cachedCount == 0 -> stringResource(R.string.settings_cache_none)
                    else -> {
                        val count = stats!!.cachedCount
                        pluralStringResource(
                            R.plurals.settings_cache_summary,
                            count,
                            count,
                            formatBytes(stats!!.bytes),
                        )
                    }
                },
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            OutlinedButton(
                onClick = { confirmClear = true },
                // Clearing removes every library row, cached or not, so one
                // unanalysed song is still something to clear.
                enabled = !clearing && (stats?.libraryCount ?: 0) > 0,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(stringResource(R.string.settings_cache_clear))
            }

            HorizontalDivider(Modifier.padding(vertical = 4.dp))

            // About
            SectionTitle(R.string.settings_about_title)
            Text(stringResource(R.string.app_name), style = MaterialTheme.typography.titleSmall)
            Text(
                stringResource(R.string.settings_version, version),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Hint(stringResource(R.string.settings_offline_note))
            OutlinedButton(
                onClick = { showLicenses = true },
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(stringResource(R.string.licenses_title))
            }
        }
    }

    if (confirmClear) {
        AlertDialog(
            onDismissRequest = { if (!clearing) confirmClear = false },
            title = { Text(stringResource(R.string.settings_cache_clear_title)) },
            text = { Text(stringResource(R.string.settings_cache_clear_message)) },
            confirmButton = {
                TextButton(
                    enabled = !clearing,
                    onClick = {
                        confirmClear = false
                        clearing = true
                        scope.launch {
                            stats = withContext(Dispatchers.IO) {
                                store.clearLibrary()
                                store.analysisCacheStats()
                            }
                            clearing = false
                        }
                    },
                ) {
                    Text(stringResource(R.string.action_clear))
                }
            },
            dismissButton = {
                TextButton(enabled = !clearing, onClick = { confirmClear = false }) {
                    Text(stringResource(R.string.action_cancel))
                }
            },
        )
    }

    if (showLicenses) {
        LicenseDialog(onDismiss = { showLicenses = false })
    }
}

/**
 * The third-party notices, shipped as `res/raw/licenses.txt`.
 *
 * MIT and ISC both require the notice to travel with the binary, and the APK
 * carries lv-chordia's weights, its DSP tables and ONNX Runtime — so the text
 * has to be reachable from inside the app, not just from the repository.
 */
@Composable
private fun LicenseDialog(onDismiss: () -> Unit) {
    val resources = LocalResources.current
    val body = remember {
        runCatching {
            resources.openRawResource(R.raw.licenses)
                .bufferedReader()
                .use { it.readText() }
        }.getOrElse { resources.getString(R.string.licenses_unreadable) }
    }

    Dialog(onDismissRequest = onDismiss) {
        Surface(
            shape = MaterialTheme.shapes.large,
            color = MaterialTheme.colorScheme.surfaceContainerHigh,
        ) {
            Column(Modifier.padding(start = 20.dp, end = 20.dp, top = 20.dp, bottom = 8.dp)) {
                Text(stringResource(R.string.licenses_title), style = MaterialTheme.typography.titleLarge)
                Spacer(Modifier.height(12.dp))
                Text(
                    body,
                    style = MaterialTheme.typography.bodySmall.copy(
                        fontFamily = FontFamily.Monospace,
                        fontSize = 11.sp,
                    ),
                    modifier = Modifier
                        .heightIn(max = 460.dp)
                        .verticalScroll(rememberScrollState()),
                )
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                    TextButton(onClick = onDismiss) { Text(stringResource(R.string.action_close)) }
                }
            }
        }
    }
}

private fun ThemeMode.labelRes(): Int = when (this) {
    ThemeMode.SYSTEM -> R.string.theme_system
    ThemeMode.LIGHT -> R.string.theme_light
    ThemeMode.DARK -> R.string.theme_dark
    ThemeMode.AMOLED -> R.string.theme_amoled
}

private fun KeepAwakeMode.labelRes(): Int = when (this) {
    KeepAwakeMode.SONG_SCREEN -> R.string.keep_awake_song
    KeepAwakeMode.PLAYING -> R.string.keep_awake_playing
    KeepAwakeMode.OFF -> R.string.keep_awake_off
}

@Composable
private fun SectionTitle(res: Int) {
    Text(
        stringResource(res),
        style = MaterialTheme.typography.titleMedium,
        fontWeight = FontWeight.SemiBold,
    )
}

@Composable
private fun Hint(text: String) {
    Text(
        text,
        style = MaterialTheme.typography.bodySmall,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
}

@Composable
private fun ToggleRow(
    title: String,
    subtitle: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
) {
    Row(
        Modifier
            .fillMaxWidth()
            .padding(vertical = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(title, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.Medium)
            Text(
                subtitle,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        Switch(checked = checked, onCheckedChange = onCheckedChange)
    }
}
