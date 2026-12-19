package id.chromachord.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import id.chromachord.R
import id.chromachord.analysis.Diagram
import id.chromachord.analysis.Voicing

/**
 * One guitar fingering, drawn from its fret numbers.
 *
 * Fret numbers are relative to the capo, so the neck starts at the capo. An
 * open-position shape shows the nut; a shape further up shows its starting
 * fret instead.
 */
@Composable
fun ChordDiagram(voicing: Voicing, modifier: Modifier = Modifier) {
    val colors = MaterialTheme.colorScheme
    val textMeasurer = rememberTextMeasurer()

    Canvas(modifier) {
        val stringCount = 6
        val fretCount = 5
        val left = 16.dp.toPx()
        val right = size.width - 8.dp.toPx()
        val top = 20.dp.toPx()
        val bottom = size.height - 10.dp.toPx()
        val dx = (right - left) / (stringCount - 1)
        val dy = (bottom - top) / fretCount
        val thin = 1.dp.toPx()
        val muted = colors.onSurfaceVariant
        val line = colors.onSurface.copy(alpha = 0.45f)
        val dot = colors.primary

        for (string in 0 until stringCount) {
            drawLine(
                color = line,
                start = Offset(left + string * dx, top),
                end = Offset(left + string * dx, bottom),
                strokeWidth = thin,
            )
        }
        for (fret in 0..fretCount) {
            drawLine(
                color = line,
                start = Offset(left, top + fret * dy),
                end = Offset(right, top + fret * dy),
                strokeWidth = thin,
            )
        }

        if (voicing.minFret <= 1) {
            drawLine(
                color = colors.onSurface,
                start = Offset(left, top),
                end = Offset(right, top),
                strokeWidth = 3.dp.toPx(),
            )
        } else {
            drawText(
                textMeasurer = textMeasurer,
                text = "${voicing.minFret}fr",
                topLeft = Offset(0f, top + dy / 2 - 6.dp.toPx()),
                style = TextStyle(fontSize = 9.sp, color = colors.onSurfaceVariant),
            )
        }

        val base = if (voicing.minFret >= 2) voicing.minFret else 1

        // Muted and open markers sit above the nut.
        val markerY = top - 9.dp.toPx()
        for (string in 0 until stringCount) {
            val fret = voicing.frets[string]
            val x = left + string * dx
            when {
                fret < 0 -> {
                    val r = 2.5.dp.toPx()
                    drawLine(muted, Offset(x - r, markerY - r), Offset(x + r, markerY + r), 1.2.dp.toPx())
                    drawLine(muted, Offset(x - r, markerY + r), Offset(x + r, markerY - r), 1.2.dp.toPx())
                }

                fret == 0 -> drawCircle(
                    color = muted,
                    radius = 3.dp.toPx(),
                    center = Offset(x, markerY),
                    style = Stroke(1.2.dp.toPx()),
                )
            }
        }

        val barre = voicing.barre
        val barreRow = barre?.let { it - base }?.takeIf { it in 0 until fretCount }
        if (barre != null && barreRow != null) {
            val covered = (0 until stringCount).filter { voicing.frets[it] == barre }
            if (covered.isNotEmpty()) {
                val radius = minOf(dx, dy) * 0.30f
                val x1 = left + covered.first() * dx
                val x2 = left + covered.last() * dx
                val y = top + (barreRow + 0.5f) * dy
                drawRoundRect(
                    color = dot,
                    topLeft = Offset(x1 - radius, y - radius),
                    size = Size(x2 - x1 + radius * 2, radius * 2),
                    cornerRadius = CornerRadius(radius, radius),
                )
            }
        }

        val dotRadius = minOf(dx, dy) * 0.30f
        for (string in 0 until stringCount) {
            val fret = voicing.frets[string]
            if (fret < 1 || fret == barre) continue
            val row = fret - base
            if (row !in 0 until fretCount) continue
            drawCircle(
                color = dot,
                radius = dotRadius,
                center = Offset(left + string * dx, top + (row + 0.5f) * dy),
            )
        }
    }
}

/** The shapes for one chord, side by side, with the capo noted. */
@Composable
fun ChordDiagramStrip(
    diagram: Diagram?,
    capo: Int,
    modifier: Modifier = Modifier,
) {
    val voicings = diagram?.voicings.orEmpty().take(2)
    Column(modifier) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (voicings.isEmpty()) {
                Box(Modifier.height(96.dp)) {
                    Text(
                        stringResource(R.string.no_diagram),
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            } else {
                for (voicing in voicings) {
                    ChordDiagram(
                        voicing = voicing,
                        modifier = Modifier
                            .width(84.dp)
                            .height(108.dp),
                    )
                }
            }
        }
        if (capo > 0) {
            Text(
                stringResource(R.string.chord_capo, capo),
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.primary,
                modifier = Modifier.padding(top = 2.dp),
            )
        }
    }
}
