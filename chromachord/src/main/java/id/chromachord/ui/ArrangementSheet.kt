package id.chromachord.ui

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import id.chromachord.R
import kotlin.math.abs
import kotlin.math.roundToInt

/** The three display controls, plus a way to redo the analysis. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ArrangementSheet(
    transpose: Int,
    capo: Int,
    simplify: Boolean,
    onBass: Boolean,
    onTranspose: (Int) -> Unit,
    onCapo: (Int) -> Unit,
    onSimplify: (Boolean) -> Unit,
    onOnBass: (Boolean) -> Unit,
    onReanalyze: () -> Unit,
    onDismiss: () -> Unit,
) {
    val sheetState = rememberModalBottomSheetState()
    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = sheetState) {
        Column(
            Modifier
                .fillMaxWidth()
                // The sheet opens at half height; the controls plus the
                // re-analyse button do not fit in that, so let it scroll rather
                // than clip the last button.
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp)
                .padding(bottom = 32.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Text(stringResource(R.string.sheet_title), style = MaterialTheme.typography.titleLarge)

            Spacer(Modifier.height(4.dp))
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                Text(stringResource(R.string.label_transpose), style = MaterialTheme.typography.titleSmall)
                Text(
                    if (transpose == 0) {
                        stringResource(R.string.transpose_original)
                    } else {
                        pluralStringResource(
                            R.plurals.transpose_semitones,
                            abs(transpose),
                            transpose,
                        )
                    },
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.primary,
                )
            }
            Slider(
                value = transpose.toFloat(),
                onValueChange = { onTranspose(it.roundToInt().coerceIn(-6, 6)) },
                valueRange = -6f..6f,
                steps = 11,
            )
            Text(
                stringResource(R.string.transpose_hint),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )

            Spacer(Modifier.height(4.dp))
            Text(stringResource(R.string.label_capo), style = MaterialTheme.typography.titleSmall)
            Row(
                Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                for (fret in 0..7) {
                    FilterChip(
                        selected = capo == fret,
                        onClick = { onCapo(fret) },
                        label = {
                            Text(
                                if (fret == 0) {
                                    stringResource(R.string.capo_none)
                                } else {
                                    fret.toString()
                                },
                            )
                        },
                    )
                }
            }
            Text(
                stringResource(R.string.capo_hint),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )

            Spacer(Modifier.height(4.dp))
            ToggleRow(
                title = stringResource(R.string.simplify_title),
                subtitle = stringResource(R.string.simplify_subtitle),
                checked = simplify,
                onCheckedChange = onSimplify,
            )
            ToggleRow(
                title = stringResource(R.string.onbass_title),
                subtitle = stringResource(R.string.onbass_subtitle),
                checked = onBass,
                onCheckedChange = onOnBass,
            )

            Spacer(Modifier.height(8.dp))
            OutlinedButton(
                onClick = {
                    onDismiss()
                    onReanalyze()
                },
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(stringResource(R.string.action_reanalyze))
            }
        }
    }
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
            .padding(vertical = 4.dp),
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
