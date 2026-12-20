package id.chromachord.ui

import android.Manifest
import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Check
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import id.chromachord.R
import id.chromachord.audio.NoteReading
import id.chromachord.audio.TunerEngine
import id.chromachord.audio.TunerInstrument
import java.util.Locale
import kotlin.math.abs
import kotlin.math.roundToInt

/**
 * Full-page tuner: listens to the microphone only while visible and shows the
 * nearest equal-tempered note, its frequency, and the cents offset.
 *
 * The screen has three main states: an explanation card before the microphone
 * permission is granted, an "open settings" card when Android will not show
 * the dialog again, and the live tuning surface once listening. The audio stream
 * never touches disk — [TunerEngine] keeps one rolling buffer in memory.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TunerScreen(
    instrument: TunerInstrument,
    onBack: () -> Unit,
) {
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    val engine = remember { TunerEngine() }
    val mainHandler = remember { Handler(Looper.getMainLooper()) }

    fun hasMicrophonePermission(): Boolean =
        context.checkSelfPermission(Manifest.permission.RECORD_AUDIO) ==
            PackageManager.PERMISSION_GRANTED

    var hasPermission by remember { mutableStateOf(hasMicrophonePermission()) }
    var denied by rememberSaveable { mutableStateOf(false) }
    var resumed by remember { mutableStateOf(false) }
    var reading by remember { mutableStateOf<NoteReading?>(null) }
    var micError by remember { mutableStateOf(false) }

    val permissionLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { granted ->
        hasPermission = granted
        denied = !granted
    }

    DisposableEffect(lifecycleOwner) {
        val owner = lifecycleOwner
        val observer = LifecycleEventObserver { _, event ->
            when (event) {
                Lifecycle.Event.ON_RESUME -> {
                    hasPermission = hasMicrophonePermission()
                    resumed = true
                }

                Lifecycle.Event.ON_PAUSE, Lifecycle.Event.ON_STOP -> resumed = false
                else -> Unit
            }
        }
        owner.lifecycle.addObserver(observer)
        resumed = owner.lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED)
        hasPermission = hasMicrophonePermission()
        onDispose {
            owner.lifecycle.removeObserver(observer)
            engine.stop()
        }
    }

    LaunchedEffect(instrument) {
        engine.setInstrument(instrument)
    }

    DisposableEffect(hasPermission, resumed) {
        var active = true
        if (hasPermission && resumed) {
            micError = false
            reading = null
            engine.setInstrument(instrument)
            engine.start(
                onReading = { note ->
                    mainHandler.post { if (active) reading = note }
                },
                onError = {
                    mainHandler.post {
                        if (active) {
                            micError = true
                            reading = null
                        }
                    }
                },
            )
        } else {
            engine.stop()
            reading = null
        }
        onDispose {
            active = false
            engine.stop()
        }
    }

    val activity = context.findActivity()
    val rationale = activity?.shouldShowRequestPermissionRationale(
        Manifest.permission.RECORD_AUDIO,
    ) == true
    val blocked = denied && !rationale

    Scaffold(
        containerColor = MaterialTheme.colorScheme.surface,
        topBar = {
            TopAppBar(
                title = { Text(stringResource(R.string.tuner_title)) },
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
        if (!hasPermission) {
            TunerPermissionContent(
                blocked = blocked,
                denied = denied,
                onAllow = {
                    denied = false
                    permissionLauncher.launch(Manifest.permission.RECORD_AUDIO)
                },
                onOpenSettings = { context.openAppSettings() },
                modifier = Modifier.padding(padding),
            )
        } else {
            TunerContent(
                instrument = instrument,
                reading = reading,
                micError = micError,
                modifier = Modifier.padding(padding),
            )
        }
    }
}

@Composable
private fun TunerContent(
    instrument: TunerInstrument,
    reading: NoteReading?,
    micError: Boolean,
    modifier: Modifier = Modifier,
) {
    val colors = MaterialTheme.colorScheme
    Box(
        modifier = modifier
            .fillMaxSize()
            .background(colors.surface),
        contentAlignment = Alignment.TopCenter,
    ) {
        Row(
            modifier = Modifier
                .fillMaxHeight()
                .widthIn(max = 560.dp)
                .fillMaxWidth(),
        ) {
            SignalRail(
                reading = reading,
                modifier = Modifier
                    .weight(0.15f)
                    .fillMaxHeight(),
            )
            VerticalRule()
            TunerCenter(
                instrument = instrument,
                reading = reading,
                micError = micError,
                modifier = Modifier
                    .weight(0.70f)
                    .fillMaxHeight(),
            )
            VerticalRule()
            ReferenceRail(
                inTune = reading?.inTune == true,
                modifier = Modifier
                    .weight(0.15f)
                    .fillMaxHeight(),
            )
        }
    }
}

@Composable
private fun VerticalRule() {
    Box(
        Modifier
            .fillMaxHeight()
            .width(1.dp)
            .background(MaterialTheme.colorScheme.outlineVariant),
    )
}

@Composable
private fun SignalRail(
    reading: NoteReading?,
    modifier: Modifier = Modifier,
) {
    val colors = MaterialTheme.colorScheme
    val lit = signalSegmentCount(reading?.confidence)
    Column(
        modifier = modifier
            .background(colors.surfaceContainerLow)
            .padding(vertical = 10.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.SpaceBetween,
    ) {
        Box(
            modifier = Modifier
                .height(56.dp)
                .fillMaxWidth(),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = stringResource(R.string.tuner_signal).uppercase(),
                style = MaterialTheme.typography.labelSmall,
                color = colors.onSurfaceVariant,
                fontWeight = FontWeight.SemiBold,
                fontSize = 10.sp,
                letterSpacing = 0.8.sp,
                maxLines = 1,
                modifier = Modifier.rotate(-90f),
            )
        }
        BoxWithConstraints(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth(),
            contentAlignment = Alignment.Center,
        ) {
            val gap = 3.dp
            val usable = (maxHeight - gap * (SIGNAL_SEGMENTS - 1).toFloat())
                .coerceAtLeast(1.dp)
            val segmentHeight = (usable / SIGNAL_SEGMENTS.toFloat())
                .coerceIn(3.dp, 12.dp)
            Column(
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(gap, Alignment.CenterVertically),
            ) {
                for (index in 0 until SIGNAL_SEGMENTS) {
                    val on = index >= SIGNAL_SEGMENTS - lit
                    Box(
                        Modifier
                            .width(12.dp)
                            .height(segmentHeight)
                            .background(
                                color = if (on) colors.primary else colors.surfaceVariant,
                                shape = RoundedCornerShape(3.dp),
                            ),
                    )
                }
            }
        }
        Text(
            text = stringResource(R.string.tuner_level),
            style = MaterialTheme.typography.labelSmall,
            color = colors.onSurfaceVariant,
            fontSize = 9.sp,
            maxLines = 1,
        )
    }
}

@Composable
private fun ReferenceRail(
    inTune: Boolean,
    modifier: Modifier = Modifier,
) {
    val colors = MaterialTheme.colorScheme
    Column(
        modifier = modifier
            .background(colors.surfaceContainerLow)
            .padding(vertical = 10.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.SpaceBetween,
    ) {
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            Text(
                text = stringResource(R.string.tuner_a4),
                style = MaterialTheme.typography.labelMedium,
                color = colors.onSurfaceVariant,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
            )
            Text(
                text = stringResource(R.string.tuner_440_hz),
                style = MaterialTheme.typography.labelSmall,
                color = colors.onSurfaceVariant,
                fontSize = 9.sp,
                maxLines = 1,
            )
        }
        if (inTune) {
            Surface(
                modifier = Modifier.size(28.dp),
                shape = CircleShape,
                color = colors.primaryContainer,
                contentColor = colors.onPrimaryContainer,
            ) {
                Box(contentAlignment = Alignment.Center) {
                    Icon(
                        imageVector = Icons.Filled.Check,
                        contentDescription = null,
                        modifier = Modifier.size(16.dp),
                    )
                }
            }
        } else {
            Surface(
                modifier = Modifier.size(28.dp),
                shape = CircleShape,
                color = colors.surface,
                border = BorderStroke(1.dp, colors.outlineVariant),
            ) {}
        }
    }
}

@Composable
private fun TunerCenter(
    instrument: TunerInstrument,
    reading: NoteReading?,
    micError: Boolean,
    modifier: Modifier = Modifier,
) {
    val colors = MaterialTheme.colorScheme
    val divider = colors.outlineVariant
    Column(modifier = modifier) {
        StatusStrip(
            instrument = instrument,
            micError = micError,
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth(),
        )
        NotePanel(
            reading = reading,
            micError = micError,
            modifier = Modifier
                .weight(6.75f)
                .fillMaxWidth(),
        )
        ReadoutRow(
            reading = reading,
            modifier = Modifier
                .weight(1.25f)
                .fillMaxWidth()
                .background(colors.surfaceContainerLow)
                .drawBehind {
                    drawLine(divider, Offset.Zero, Offset(size.width, 0f), 1.dp.toPx())
                },
        )
        CentsErrorBar(
            cents = reading?.cents,
            inTune = reading?.inTune == true,
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .background(colors.surfaceContainerLow)
                .drawBehind {
                    drawLine(divider, Offset.Zero, Offset(size.width, 0f), 1.dp.toPx())
                },
        )
    }
}

@Composable
private fun StatusStrip(
    instrument: TunerInstrument,
    micError: Boolean,
    modifier: Modifier = Modifier,
) {
    val colors = MaterialTheme.colorScheme
    val statusColor = if (micError) colors.error else colors.primary
    Row(
        modifier = modifier.padding(horizontal = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(
            modifier = Modifier.weight(1f),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(
                Modifier
                    .size(6.dp)
                    .background(statusColor, CircleShape),
            )
            Spacer(Modifier.width(5.dp))
            Text(
                text = stringResource(
                    if (micError) R.string.tuner_status_error else R.string.tuner_listening,
                ),
                style = MaterialTheme.typography.labelSmall,
                color = statusColor,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        Spacer(Modifier.width(6.dp))
        Text(
            text = stringResource(instrument.labelRes()),
            style = MaterialTheme.typography.labelSmall,
            color = colors.onSurfaceVariant,
            maxLines = 1,
        )
    }
}

@Composable
private fun NotePanel(
    reading: NoteReading?,
    micError: Boolean,
    modifier: Modifier = Modifier,
) {
    val colors = MaterialTheme.colorScheme
    BoxWithConstraints(
        modifier = modifier.padding(horizontal = 8.dp),
        contentAlignment = Alignment.Center,
    ) {
        val noteSp = minOf(maxWidth.value * 0.58f, maxHeight.value * 0.52f)
            .coerceIn(56f, 180f)
        val octaveSp = (noteSp * 0.22f).coerceIn(18f, 38f)
        val noteColor = when {
            reading == null -> colors.onSurfaceVariant.copy(alpha = 0.55f)
            reading.inTune -> colors.primary
            else -> colors.onSurface
        }
        Column(
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center,
        ) {
            Row(
                horizontalArrangement = Arrangement.Center,
                verticalAlignment = Alignment.Top,
            ) {
                Text(
                    text = reading?.noteName
                        ?: stringResource(R.string.tuner_note_placeholder),
                    fontSize = if (reading == null) (noteSp * 0.42f).sp else noteSp.sp,
                    lineHeight = if (reading == null) {
                        (noteSp * 0.62f).sp
                    } else {
                        (noteSp * 1.0f).sp
                    },
                    fontWeight = if (reading == null) FontWeight.Normal else FontWeight.SemiBold,
                    color = noteColor,
                    maxLines = 1,
                    softWrap = false,
                )
                if (reading != null) {
                    Text(
                        text = reading.octave.toString(),
                        fontSize = octaveSp.sp,
                        lineHeight = (octaveSp * 1.05f).sp,
                        fontWeight = FontWeight.SemiBold,
                        color = colors.onSurfaceVariant,
                        modifier = Modifier.padding(
                            start = 4.dp,
                            top = (noteSp * 0.10f).dp,
                        ),
                    )
                }
            }
            if (!micError) {
                Spacer(Modifier.height(12.dp))
                TunerStatusPill(reading = reading)
            }
            val hint = when {
                micError -> stringResource(R.string.tuner_error_mic)
                reading == null -> stringResource(R.string.tuner_hint)
                else -> null
            }
            if (hint != null) {
                Spacer(Modifier.height(8.dp))
                Text(
                    text = hint,
                    style = MaterialTheme.typography.bodySmall,
                    color = if (micError) colors.error else colors.onSurfaceVariant,
                    textAlign = TextAlign.Center,
                    modifier = Modifier.widthIn(max = 230.dp),
                )
            }
        }
    }
}

@Composable
private fun TunerStatusPill(reading: NoteReading?) {
    val colors = MaterialTheme.colorScheme
    val container = when {
        reading == null -> colors.surfaceVariant
        reading.inTune -> colors.primaryContainer
        else -> colors.secondaryContainer
    }
    val content = when {
        reading == null -> colors.onSurfaceVariant
        reading.inTune -> colors.onPrimaryContainer
        else -> colors.onSecondaryContainer
    }
    val label = stringResource(
        when {
            reading == null -> R.string.tuner_status_waiting
            reading.inTune -> R.string.tuner_status_in_tune
            reading.needsTuneUp -> R.string.tuner_status_tune_up
            else -> R.string.tuner_status_tune_down
        },
    )
    Surface(
        shape = RoundedCornerShape(50),
        color = container,
        contentColor = content,
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 12.dp, vertical = 5.dp),
            horizontalArrangement = Arrangement.spacedBy(4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (reading?.inTune == true) {
                Icon(
                    imageVector = Icons.Filled.Check,
                    contentDescription = null,
                    modifier = Modifier.size(13.dp),
                )
            }
            Text(
                text = label,
                style = MaterialTheme.typography.labelMedium,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
            )
        }
    }
}

@Composable
private fun ReadoutRow(
    reading: NoteReading?,
    modifier: Modifier = Modifier,
) {
    val colors = MaterialTheme.colorScheme
    val cents = reading?.cents
    val rounded = cents?.let { abs(it.roundToInt()) } ?: 0
    Row(
        modifier = modifier.padding(horizontal = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = stringResource(
                R.string.tuner_frequency,
                reading?.let { formatFrequency(it.frequencyHz) }
                    ?: stringResource(R.string.placeholder_dash),
            ),
            fontSize = 18.sp,
            fontWeight = FontWeight.SemiBold,
            color = colors.onSurface,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        Spacer(Modifier.width(8.dp))
        Text(
            text = pluralStringResource(
                R.plurals.tuner_cents,
                rounded,
                cents?.let { formatCents(it) }
                    ?: stringResource(R.string.placeholder_dash),
            ),
            fontSize = 14.sp,
            fontWeight = if (cents != null) FontWeight.SemiBold else FontWeight.Normal,
            color = when {
                cents == null -> colors.onSurfaceVariant
                reading.inTune -> colors.primary
                else -> colors.onSurface
            },
            maxLines = 1,
        )
    }
}

@Composable
private fun CentsErrorBar(
    cents: Double?,
    inTune: Boolean,
    modifier: Modifier = Modifier,
) {
    val colors = MaterialTheme.colorScheme
    val textMeasurer = rememberTextMeasurer()
    val axisCaption = stringResource(R.string.tuner_cents_axis)
    val target = (cents ?: 0.0).coerceIn(-50.0, 50.0).toFloat()
    val needle by animateFloatAsState(
        targetValue = target,
        animationSpec = tween(durationMillis = 120, easing = LinearEasing),
        label = "tuner_needle",
    )
    val indicatorAlpha by animateFloatAsState(
        targetValue = if (cents == null) 0f else 1f,
        animationSpec = tween(durationMillis = 150),
        label = "tuner_needle_alpha",
    )
    val accent = if (inTune) colors.primary else colors.onSurfaceVariant
    val surface = colors.surfaceContainerLow
    val track = colors.outlineVariant
    val majorTick = colors.outline
    val minorTick = colors.outlineVariant
    val labelColor = colors.onSurfaceVariant

    Canvas(modifier = modifier) {
        val left = 10.dp.toPx()
        val right = size.width - 10.dp.toPx()
        val trackWidth = (right - left).coerceAtLeast(1f)
        val compact = size.height < 48.dp.toPx()
        val barY = size.height * (if (compact) 0.32f else 0.36f)
        val barHeight = 4.dp.toPx()
        val centerX = left + trackWidth / 2f

        drawRoundRect(
            color = track,
            topLeft = Offset(left, barY - barHeight / 2f),
            size = Size(trackWidth, barHeight),
            cornerRadius = CornerRadius(barHeight / 2f),
        )
        for (value in CENT_SCALE_MINOR) {
            val x = left + (value + 50) / 100f * trackWidth
            drawLine(
                color = minorTick,
                start = Offset(x, barY - barHeight * 1.1f),
                end = Offset(x, barY + barHeight * 1.1f),
                strokeWidth = 1.dp.toPx(),
                cap = StrokeCap.Round,
            )
        }
        for (value in CENT_SCALE_MAJOR) {
            val x = left + (value + 50) / 100f * trackWidth
            val half = if (value == 0) barHeight * 2f else barHeight * 1.6f
            drawLine(
                color = majorTick,
                start = Offset(x, barY - half),
                end = Offset(x, barY + half),
                strokeWidth = if (value == 0) 1.3.dp.toPx() else 1.dp.toPx(),
                cap = StrokeCap.Round,
            )
        }
        if (indicatorAlpha > 0f) {
            val needleX = left + (needle + 50f) / 100f * trackWidth
            val fillStart = minOf(centerX, needleX)
            val fillWidth = abs(needleX - centerX)
            if (fillWidth > 0.5f) {
                drawRoundRect(
                    color = accent.copy(alpha = indicatorAlpha),
                    topLeft = Offset(fillStart, barY - barHeight / 2f),
                    size = Size(fillWidth, barHeight),
                    cornerRadius = CornerRadius(barHeight / 2f),
                )
            }
            val needleTop = (barY - barHeight * 2.4f).coerceAtLeast(1.dp.toPx())
            drawLine(
                color = accent.copy(alpha = indicatorAlpha),
                start = Offset(needleX, needleTop),
                end = Offset(needleX, barY + barHeight * 2.2f),
                strokeWidth = 2.4.dp.toPx(),
                cap = StrokeCap.Round,
            )
            drawCircle(
                color = surface,
                radius = 3.dp.toPx(),
                center = Offset(needleX, barY),
            )
            drawCircle(
                color = accent.copy(alpha = indicatorAlpha),
                radius = 3.dp.toPx(),
                center = Offset(needleX, barY),
                style = Stroke(width = 1.6.dp.toPx()),
            )
        }

        val labelSize = if (compact) 7.sp else 9.sp
        val labelStyle = TextStyle(
            fontSize = labelSize,
            color = labelColor,
            fontWeight = FontWeight.Medium,
        )
        val labelTop = size.height * (if (compact) 0.60f else 0.56f)
        for (value in CENT_SCALE_MAJOR) {
            val layout = textMeasurer.measure(
                text = CENT_SCALE_LABELS[value] ?: value.toString(),
                style = labelStyle,
            )
            val x = left + (value + 50) / 100f * trackWidth
            val maxX = (size.width - layout.size.width).coerceAtLeast(0f)
            drawText(
                textLayoutResult = layout,
                topLeft = Offset(
                    x = (x - layout.size.width / 2f).coerceIn(0f, maxX),
                    y = labelTop,
                ),
            )
        }
        if (!compact) {
            val caption = textMeasurer.measure(
                text = axisCaption,
                style = TextStyle(
                    fontSize = 7.sp,
                    color = labelColor.copy(alpha = 0.85f),
                    fontWeight = FontWeight.Medium,
                    letterSpacing = 1.sp,
                ),
            )
            drawText(
                textLayoutResult = caption,
                topLeft = Offset(
                    x = (size.width - caption.size.width) / 2f,
                    y = labelTop + caption.size.height + 1.dp.toPx(),
                ),
            )
        }
    }
}

internal const val SIGNAL_SEGMENTS = 11

internal fun signalSegmentCount(confidence: Double?, segments: Int = SIGNAL_SEGMENTS): Int {
    if (confidence == null || !confidence.isFinite() || segments <= 0) return 0
    return (confidence.coerceIn(0.0, 1.0) * segments).roundToInt()
}

private val CENT_SCALE_MAJOR = listOf(-50, -20, 0, 20, 50)
private val CENT_SCALE_MINOR = listOf(-40, -30, -10, 10, 30, 40)
private val CENT_SCALE_LABELS = mapOf(
    -50 to "\u221250",
    -20 to "\u221220",
    0 to "0",
    20 to "+20",
    50 to "+50",
)
@Composable
private fun TunerPermissionContent(
    blocked: Boolean,
    denied: Boolean,
    onAllow: () -> Unit,
    onOpenSettings: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 28.dp)
            .padding(top = 48.dp, bottom = 32.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Surface(
            modifier = Modifier.size(88.dp),
            shape = CircleShape,
            color = MaterialTheme.colorScheme.primaryContainer,
        ) {
            Box(contentAlignment = Alignment.Center) {
                Icon(
                    painter = painterResource(R.drawable.ic_tuner_mic),
                    contentDescription = null,
                    tint = MaterialTheme.colorScheme.onPrimaryContainer,
                    modifier = Modifier.size(40.dp),
                )
            }
        }
        Spacer(Modifier.height(22.dp))
        Text(
            text = stringResource(
                if (blocked) R.string.tuner_permission_blocked_title else R.string.tuner_permission_title,
            ),
            style = MaterialTheme.typography.headlineSmall,
            fontWeight = FontWeight.SemiBold,
            textAlign = TextAlign.Center,
        )
        Spacer(Modifier.height(10.dp))
        Text(
            text = stringResource(
                if (blocked) R.string.tuner_permission_blocked_body else R.string.tuner_permission_body,
            ),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            textAlign = TextAlign.Center,
        )
        if (denied && !blocked) {
            Spacer(Modifier.height(12.dp))
            Text(
                text = stringResource(R.string.tuner_permission_denied),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.error,
                textAlign = TextAlign.Center,
            )
        }
        Spacer(Modifier.height(26.dp))
        Button(
            onClick = if (blocked) onOpenSettings else onAllow,
            modifier = Modifier
                .widthIn(max = 260.dp)
                .fillMaxWidth()
                .height(48.dp),
            shape = RoundedCornerShape(24.dp),
        ) {
            Text(
                stringResource(
                    if (blocked) {
                        R.string.tuner_permission_open_settings
                    } else {
                        R.string.tuner_permission_allow
                    },
                ),
            )
        }
        Spacer(Modifier.height(14.dp))
        Text(
            text = stringResource(R.string.tuner_permission_later),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            textAlign = TextAlign.Center,
        )
    }
}

internal fun TunerInstrument.labelRes(): Int = when (this) {
    TunerInstrument.CHROMATIC -> R.string.tuner_instrument_chromatic
    TunerInstrument.GUITAR -> R.string.tuner_instrument_guitar
}

private tailrec fun Context.findActivity(): Activity? = when (this) {
    is Activity -> this
    is ContextWrapper -> baseContext.findActivity()
    else -> null
}

private fun Context.openAppSettings() {
    val intent = Intent(
        Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
        Uri.fromParts("package", packageName, null),
    )
    runCatching { startActivity(intent) }
}

fun formatFrequency(hz: Double): String {
    if (!hz.isFinite() || hz <= 0.0) return "\u2014"
    return String.format(Locale.US, "%.1f", hz)
}

fun formatCents(cents: Double): String {
    if (!cents.isFinite()) return "\u2014"
    val rounded = cents.roundToInt()
    return when {
        rounded == 0 -> "0"
        rounded > 0 -> "+$rounded"
        else -> "\u2212${-rounded}"
    }
}
