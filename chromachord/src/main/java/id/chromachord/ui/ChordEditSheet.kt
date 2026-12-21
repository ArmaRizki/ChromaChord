package id.chromachord.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import id.chromachord.R
import id.chromachord.analysis.ALL_CHORD_TYPES
import id.chromachord.analysis.ChordDraft
import id.chromachord.analysis.NO_CHORD_ROOT
import id.chromachord.analysis.ROOT_NAMES
import id.chromachord.analysis.Segment
import id.chromachord.analysis.typeSuffix

/**
 * Change one chord, split it in two or merge it into the previous one.
 *
 * The draft is in displayed pitch on purpose: the user picks the name they see.
 * `ReportEdit` converts it back to analysis pitch when it is saved, so the
 * transpose and capo controls keep working afterwards.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun ChordEditSheet(
    segment: Segment,
    index: Int,
    total: Int,
    isManual: Boolean,
    canSplit: Boolean,
    canMerge: Boolean,
    onSave: (ChordDraft) -> Unit,
    onSplit: () -> Unit,
    onMerge: () -> Unit,
    onDismiss: () -> Unit,
) {
    val sheetState = rememberModalBottomSheetState()
    var root by remember(segment) { mutableIntStateOf(segment.root) }
    var type by remember(segment) { mutableStateOf(segment.type) }
    var bassOn by remember(segment) { mutableStateOf(segment.bass != null) }
    var bass by remember(segment) { mutableIntStateOf(segment.bass ?: segment.root) }

    val noChord = root == NO_CHORD_ROOT

    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = sheetState) {
        Column(
            Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp)
                .padding(bottom = 32.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(stringResource(R.string.edit_title), style = MaterialTheme.typography.titleLarge)
            Text(
                stringResource(
                    R.string.chord_of_total,
                    index + 1,
                    total,
                    formatTime(segment.startSec),
                    formatTime(segment.endSec),
                ),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            if (isManual) {
                Text(
                    stringResource(R.string.manual_edit),
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.primary,
                )
            }

            Spacer(Modifier.height(4.dp))
            Text(stringResource(R.string.edit_root), style = MaterialTheme.typography.titleSmall)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                FilterChip(
                    selected = noChord,
                    onClick = { root = NO_CHORD_ROOT },
                    label = { Text(stringResource(R.string.chord_no_chord)) },
                )
                for (pitch in 0..11) {
                    FilterChip(
                        selected = !noChord && root == pitch,
                        onClick = {
                            root = pitch
                            if (bass == NO_CHORD_ROOT) bass = pitch
                        },
                        label = { Text(ROOT_NAMES[pitch]) },
                    )
                }
            }

            if (!noChord) {
                Spacer(Modifier.height(4.dp))
                Text(stringResource(R.string.edit_type), style = MaterialTheme.typography.titleSmall)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    for (candidate in ALL_CHORD_TYPES) {
                        FilterChip(
                            selected = type == candidate,
                            onClick = { type = candidate },
                            label = {
                                Text(ROOT_NAMES[root] + typeSuffix(candidate))
                            },
                        )
                    }
                }

                Spacer(Modifier.height(4.dp))
                Row(
                    Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        stringResource(R.string.edit_bass),
                        style = MaterialTheme.typography.titleSmall,
                        modifier = Modifier.weight(1f),
                    )
                    if (bassOn) {
                        Text(
                            ROOT_NAMES[bass],
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.primary,
                        )
                        Spacer(Modifier.width(8.dp))
                    }
                    Switch(
                        checked = bassOn,
                        onCheckedChange = { bassOn = it },
                    )
                }
                if (bassOn) {
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        for (pitch in 0..11) {
                            FilterChip(
                                selected = bass == pitch,
                                onClick = { bass = pitch },
                                label = { Text(ROOT_NAMES[pitch]) },
                            )
                        }
                    }
                }
            }

            Spacer(Modifier.height(8.dp))
            OutlinedButton(
                onClick = onSplit,
                enabled = canSplit,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(stringResource(R.string.edit_split))
            }
            Text(
                stringResource(R.string.edit_split_hint),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            OutlinedButton(
                onClick = onMerge,
                enabled = canMerge,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(stringResource(R.string.edit_merge))
            }

            Spacer(Modifier.height(8.dp))
            Row(
                Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                TextButton(onClick = onDismiss) {
                    Text(stringResource(R.string.action_cancel))
                }
                Button(
                    onClick = {
                        val draft = if (noChord) {
                            ChordDraft(NO_CHORD_ROOT, "N.C.", null)
                        } else {
                            ChordDraft(root, type, if (bassOn && bass != root) bass else null)
                        }
                        onSave(draft)
                    },
                ) {
                    Text(stringResource(R.string.action_save), fontWeight = FontWeight.Medium)
                }
            }
        }
    }
}
