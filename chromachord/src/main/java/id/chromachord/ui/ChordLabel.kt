package id.chromachord.ui

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import id.chromachord.R
import id.chromachord.analysis.Segment

/** The label drawn for a segment; only the no-chord wording is UI text. */
@Composable
fun chordLabel(segment: Segment): String =
    if (segment.isNoChord) stringResource(R.string.chord_no_chord) else segment.displayName
