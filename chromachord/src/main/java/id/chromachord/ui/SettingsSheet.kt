package id.chromachord.ui

import android.os.Build
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import id.chromachord.R
import id.chromachord.data.AnalysisCacheStats
import id.chromachord.data.SongStore
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * Home settings: theme, keep-awake, resume, default chord display, cache and
 * the About/Licenses entry.
 *
 * Every control writes straight to [SettingsState] (or, for the cache, to
 * [SongStore]); there is no Apply button because there is nothing to apply.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun SettingsSheet(
    store: SongStore,
    settings: SettingsState,
    onCacheCleared: () -> Unit,
    onShowLicenses: () -> Unit,
    onDismiss: () -> Unit,
) {
    val sheetState = rememberModalBottomSheetState()
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var stats by remember { mutableStateOf<AnalysisCacheStats?>(null) }
    var confirmClear by remember { mutableStateOf(false) }
    var clearing by remember { mutableStateOf(false) }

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

    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = sheetState) {
        Column(
            Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp)
                .padding(bottom = 32.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(stringResource(R.string.settings_title), style = MaterialTheme.typography.titleLarge)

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

            // Data / cache
            SectionTitle(R.string.settings_data_title)
            Text(stringResource(R.string.settings_cache_title), style = MaterialTheme.typography.titleSmall)
            Text(
                when {
                    stats == null -> stringResource(R.string.settings_cache_loading)
                    stats!!.songCount == 0 -> stringResource(R.string.settings_cache_empty)
                    else -> stringResource(
                        R.string.settings_cache_summary,
                        stats!!.songCount,
                        formatBytes(stats!!.bytes),
                    )
                },
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            OutlinedButton(
                onClick = { confirmClear = true },
                enabled = !clearing && (stats?.songCount ?: 0) > 0,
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
                onClick = onShowLicenses,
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
                                store.clearAllAnalyses()
                                store.analysisCacheStats()
                            }
                            clearing = false
                            onCacheCleared()
                        }
                    },
                ) {
                    Text(stringResource(R.string.action_delete))
                }
            },
            dismissButton = {
                TextButton(enabled = !clearing, onClick = { confirmClear = false }) {
                    Text(stringResource(R.string.action_cancel))
                }
            },
        )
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
