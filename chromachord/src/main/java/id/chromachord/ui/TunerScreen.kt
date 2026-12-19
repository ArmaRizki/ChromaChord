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
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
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
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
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
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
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
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlin.math.sin

/**
 * Full-page tuner: listens to the microphone only while visible and shows the
 * nearest equal-tempered note, its frequency, and the cents offset.
 *
 * The screen has three main states: an explanation card before the microphone
 * permission is granted, an "open settings" card when Android will not show
 * the dialog again, and the live note card once listening. The audio stream
 * never touches disk — [TunerEngine] keeps one rolling buffer in memory.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TunerScreen(onBack: () -> Unit) {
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
    var instrument by rememberSaveable { mutableStateOf(TunerInstrument.CHROMATIC) }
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
                onInstrumentChange = { instrument = it },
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
    onInstrumentChange: (TunerInstrument) -> Unit,
    reading: NoteReading?,
    micError: Boolean,
    modifier: Modifier = Modifier,
) {
    val dark = MaterialTheme.colorScheme.surface.luminance() < 0.5f
    val good = if (dark) Color(0xFF8FD8B8) else Color(0xFF2F7D5D)
    val goodContainer = if (dark) Color(0xFF173D2E) else Color(0xFFCDE9DC)
    val goodOnContainer = if (dark) Color(0xFFA7F0CE) else Color(0xFF0F4F39)
    val warn = if (dark) Color(0xFFF2B76A) else Color(0xFF9A5B12)
    val warnContainer = if (dark) Color(0xFF4A3212) else Color(0xFFFFE0B5)
    val warnOnContainer = if (dark) Color(0xFFFFD8A8) else Color(0xFF5A3600)

    Column(
        modifier = modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 16.dp)
            .padding(top = 4.dp, bottom = 28.dp),
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for (option in TunerInstrument.entries) {
                FilterChip(
                    selected = instrument == option,
                    onClick = { onInstrumentChange(option) },
                    label = { Text(stringResource(option.labelRes())) },
                )
            }
        }

        Surface(
            modifier = Modifier
                .fillMaxWidth()
                .padding(top = 14.dp),
            shape = RoundedCornerShape(28.dp),
            color = MaterialTheme.colorScheme.surfaceContainer,
        ) {
            Column(
                modifier = Modifier.padding(start = 16.dp, end = 16.dp, top = 15.dp, bottom = 14.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Box(
                            Modifier
                                .size(7.dp)
                                .background(
                                    if (micError) MaterialTheme.colorScheme.error else good,
                                    CircleShape,
                                ),
                        )
                        Spacer(Modifier.width(6.dp))
                        Text(
                            text = stringResource(
                                if (micError) R.string.tuner_status_error else R.string.tuner_listening,
                            ),
                            style = MaterialTheme.typography.labelMedium,
                            color = if (micError) MaterialTheme.colorScheme.error else good,
                            fontWeight = FontWeight.Medium,
                        )
                    }
                    Text(
                        text = stringResource(R.string.tuner_reference),
                        style = MaterialTheme.typography.labelMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }

                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(top = 8.dp),
                    horizontalArrangement = Arrangement.Center,
                    verticalAlignment = Alignment.Top,
                ) {
                    Text(
                        text = reading?.noteName ?: stringResource(R.string.placeholder_dash),
                        fontSize = if (reading != null) 76.sp else 64.sp,
                        lineHeight = 82.sp,
                        fontWeight = FontWeight.SemiBold,
                        color = MaterialTheme.colorScheme.onSurface,
                    )
                    if (reading != null) {
                        Text(
                            text = reading.octave.toString(),
                            fontSize = 24.sp,
                            lineHeight = 30.sp,
                            fontWeight = FontWeight.Medium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.padding(top = 10.dp, start = 3.dp),
                        )
                    }
                }

                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(28.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    if (!micError) {
                        val pillBackground = when {
                            reading == null -> MaterialTheme.colorScheme.onSurface.copy(alpha = 0.08f)
                            reading.inTune -> goodContainer
                            else -> warnContainer
                        }
                        val pillForeground = when {
                            reading == null -> MaterialTheme.colorScheme.onSurfaceVariant
                            reading.inTune -> goodOnContainer
                            else -> warnOnContainer
                        }
                        val pillText = when {
                            reading == null -> stringResource(R.string.tuner_status_waiting)
                            reading.inTune -> stringResource(R.string.tuner_status_in_tune)
                            reading.needsTuneUp -> stringResource(R.string.tuner_status_tune_up)
                            else -> stringResource(R.string.tuner_status_tune_down)
                        }
                        Surface(shape = RoundedCornerShape(50), color = pillBackground) {
                            Text(
                                text = pillText,
                                modifier = Modifier.padding(horizontal = 12.dp, vertical = 4.dp),
                                style = MaterialTheme.typography.labelMedium,
                                color = pillForeground,
                                fontWeight = FontWeight.SemiBold,
                            )
                        }
                    }
                }

                TunerGauge(reading = reading)

                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 8.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = stringResource(
                            R.string.tuner_frequency,
                            reading?.let { formatFrequency(it.frequencyHz) }
                                ?: stringResource(R.string.placeholder_dash),
                        ),
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold,
                    )
                    val cents = reading?.cents
                    val rounded = cents?.let { abs(it.roundToInt()) } ?: 0
                    Text(
                        text = pluralStringResource(
                            R.plurals.tuner_cents,
                            rounded,
                            cents?.let { formatCents(it) }
                                ?: stringResource(R.string.placeholder_dash),
                        ),
                        style = MaterialTheme.typography.bodyMedium,
                        color = when {
                            cents == null -> MaterialTheme.colorScheme.onSurfaceVariant
                            reading.inTune -> good
                            else -> warn
                        },
                        fontWeight = if (cents != null) FontWeight.Medium else FontWeight.Normal,
                    )
                }
            }
        }

        Spacer(Modifier.height(16.dp))
        Text(
            text = stringResource(if (micError) R.string.tuner_error_mic else R.string.tuner_hint),
            modifier = Modifier.fillMaxWidth(),
            style = MaterialTheme.typography.bodySmall,
            color = if (micError) {
                MaterialTheme.colorScheme.error
            } else {
                MaterialTheme.colorScheme.onSurfaceVariant
            },
            textAlign = TextAlign.Center,
        )
    }
}

@Composable
private fun TunerGauge(reading: NoteReading?, modifier: Modifier = Modifier) {
    val dark = MaterialTheme.colorScheme.surface.luminance() < 0.5f
    val good = if (dark) Color(0xFF8FD8B8) else Color(0xFF2F7D5D)
    val track = MaterialTheme.colorScheme.surfaceVariant
    val minorTick = MaterialTheme.colorScheme.outline
    val majorTick = MaterialTheme.colorScheme.onSurfaceVariant
    val needleColor = if (reading?.inTune == true) good else MaterialTheme.colorScheme.primary
    val pivotInner = MaterialTheme.colorScheme.surfaceContainer
    val needleAlpha = if (reading == null) 0.35f else 1f
    val target = (reading?.cents ?: 0.0).coerceIn(-50.0, 50.0).toFloat()
    val needle by animateFloatAsState(
        targetValue = target,
        animationSpec = tween(durationMillis = 120, easing = LinearEasing),
        label = "tuner_needle",
    )

    Column(
        modifier = modifier.fillMaxWidth(),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Canvas(
            Modifier
                .widthIn(max = 380.dp)
                .fillMaxWidth()
                .height(150.dp),
        ) {
            val pad = 14.dp.toPx()
            val strokeWidth = 8.dp.toPx()
            val radius = minOf(size.width / 2f - pad, size.height - pad)
            val cx = size.width / 2f
            val cy = size.height - pad
            val topLeft = Offset(cx - radius, cy - radius)
            val arcSize = Size(radius * 2f, radius * 2f)

            drawArc(
                color = track,
                startAngle = 180f,
                sweepAngle = 180f,
                useCenter = false,
                topLeft = topLeft,
                size = arcSize,
                style = Stroke(width = strokeWidth, cap = StrokeCap.Round),
            )
            // ±5 cents around dead centre: 10 of 100 cents is 18° of the arc.
            drawArc(
                color = good,
                startAngle = 261f,
                sweepAngle = 18f,
                useCenter = false,
                topLeft = topLeft,
                size = arcSize,
                style = Stroke(width = strokeWidth, cap = StrokeCap.Round),
            )

            val tickOuter = radius - strokeWidth - 3.dp.toPx()
            for (cent in -50..50 step 5) {
                val angle = Math.toRadians(180.0 + (cent + 50) / 100.0 * 180.0)
                val dx = cos(angle).toFloat()
                val dy = sin(angle).toFloat()
                val major = cent % 25 == 0
                val length = if (major) 9.dp.toPx() else 5.dp.toPx()
                drawLine(
                    color = if (major) majorTick else minorTick,
                    start = Offset(cx + dx * tickOuter, cy + dy * tickOuter),
                    end = Offset(
                        cx + dx * (tickOuter - length),
                        cy + dy * (tickOuter - length),
                    ),
                    strokeWidth = if (major) 2.dp.toPx() else 1.2.dp.toPx(),
                    cap = StrokeCap.Round,
                )
            }

            val needleAngle = Math.toRadians(180.0 + (needle + 50.0) / 100.0 * 180.0)
            val nx = cos(needleAngle).toFloat()
            val ny = sin(needleAngle).toFloat()
            val needleLength = radius * 0.82f
            drawLine(
                color = needleColor.copy(alpha = needleAlpha),
                start = Offset(cx, cy),
                end = Offset(cx + nx * needleLength, cy + ny * needleLength),
                strokeWidth = 3.5.dp.toPx(),
                cap = StrokeCap.Round,
            )
            drawCircle(
                color = needleColor.copy(alpha = needleAlpha),
                radius = 7.dp.toPx(),
                center = Offset(cx, cy),
            )
            drawCircle(pivotInner, radius = 2.5.dp.toPx(), center = Offset(cx, cy))
        }

        Row(
            modifier = Modifier
                .widthIn(max = 380.dp)
                .fillMaxWidth()
                .padding(horizontal = 4.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            for (label in GAUGE_LABELS) {
                Text(
                    text = label,
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }
}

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

private val GAUGE_LABELS = listOf("\u221250", "0", "+50")

private fun TunerInstrument.labelRes(): Int = when (this) {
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
