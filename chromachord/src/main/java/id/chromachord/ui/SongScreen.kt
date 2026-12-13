package id.chromachord.ui

import android.media.AudioAttributes
import android.media.MediaPlayer
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.core.net.toUri
import id.chromachord.R
import id.chromachord.analysis.AudioBudget
import id.chromachord.analysis.Engine
import id.chromachord.analysis.Report
import id.chromachord.analysis.Segment
import id.chromachord.analysis.deviceTotalRamBytes
import id.chromachord.audio.AudioTooLongException
import id.chromachord.audio.PcmDecoder
import id.chromachord.audio.PlaybackPitch
import id.chromachord.data.Song
import id.chromachord.data.SongStore
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.util.Locale

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SongScreen(store: SongStore, songId: Long, onBack: () -> Unit) {
    val context = LocalContext.current
    // `resources` rather than `context.getString`: the analysis coroutine runs
    // off the composition, and lint flags pulling resource values through the
    // context when a Resources handle is available.
    val resources = LocalResources.current
    val scope = rememberCoroutineScope()

    var song by remember { mutableStateOf<Song?>(null) }
    var baseJson by remember { mutableStateOf<String?>(null) }
    var report by remember { mutableStateOf<Report?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    var analyzing by remember { mutableStateOf(false) }
    var elapsed by remember { mutableIntStateOf(0) }
    var reloadKey by remember { mutableIntStateOf(0) }
    var showSheet by remember { mutableStateOf(false) }

    // Read once: RAM does not change, and the limit has to be known before the
    // first decode so an over-long file is refused instead of analysed.
    val maxSeconds = remember(context) {
        AudioBudget.maxSeconds(deviceTotalRamBytes(context))
    }

    var transpose by rememberSaveable { mutableIntStateOf(0) }
    var capo by rememberSaveable { mutableIntStateOf(0) }
    var simplify by rememberSaveable { mutableStateOf(false) }
    var onBass by rememberSaveable { mutableStateOf(true) }

    var positionSec by remember { mutableFloatStateOf(0f) }
    var durationSec by remember { mutableFloatStateOf(0f) }
    var playing by remember { mutableStateOf(false) }
    var prepared by remember { mutableStateOf(false) }
    var playbackError by remember { mutableStateOf<String?>(null) }
    var pitchUnsupported by remember { mutableStateOf(false) }

    val player = remember { MediaPlayer() }
    // Owns the pitch rule: never touch the player unless it is running or about
    // to be started. See `PlaybackPitch` for the autoplay it prevents.
    val pitch = remember {
        PlaybackPitch { factor ->
            val params = player.playbackParams
            params.pitch = factor
            player.playbackParams = params
        }
    }
    DisposableEffect(Unit) {
        // The callback fires on the thread that created the player, which is
        // the main thread here, so it may touch Compose state.
        player.setOnCompletionListener {
            playing = false
            positionSec = 0f
        }
        onDispose {
            runCatching {
                player.setOnCompletionListener(null)
                player.release()
            }
        }
    }

    // Load the cached analysis, or run one.
    LaunchedEffect(songId, reloadKey) {
        error = null
        prepared = false
        playing = false
        positionSec = 0f
        val loaded = withContext(Dispatchers.IO) { store.get(songId) }
        song = loaded
        if (loaded == null) {
            error = resources.getString(R.string.error_song_missing)
            return@LaunchedEffect
        }

        val cached = loaded.reportJson
        if (cached != null) {
            baseJson = cached
            val parsed = runCatching { Report.parse(cached) }.getOrNull()
            report = parsed
            if (parsed == null) {
                error = resources.getString(R.string.error_cache_corrupt)
            } else {
                durationSec = parsed.durationSec.toFloat()
            }
            return@LaunchedEffect
        }

        analyzing = true
        try {
            val pcm = withContext(Dispatchers.IO) {
                PcmDecoder.decode(context, loaded.uri.toUri(), maxSeconds)
            }
            val json = withContext(Dispatchers.IO) {
                Engine.analyze(context, pcm.samples, pcm.count, pcm.sampleRate, pcm.channels)
            }
            val parsed = Report.parse(json)
            withContext(Dispatchers.IO) {
                store.saveAnalysis(songId, parsed.durationSec, parsed.preview(), json)
            }
            song = withContext(Dispatchers.IO) { store.get(songId) }
            baseJson = json
            report = parsed
            durationSec = parsed.durationSec.toFloat()
        } catch (tooLong: AudioTooLongException) {
            // Say the limit, not just "too long": the number comes from this
            // device's RAM, so the same file may be fine on another phone.
            val megabytes = String
                .format(Locale.US, "%.1f", AudioBudget.BYTES_PER_SECOND / 1_000_000.0)
                .replace('.', ',')
            val limit = formatTime(tooLong.limitSec.toDouble())
            error = if (tooLong.durationSec > 0) {
                resources.getString(
                    R.string.error_too_long_known,
                    formatTime(tooLong.durationSec.toDouble()),
                    limit,
                    megabytes,
                )
            } else {
                resources.getString(R.string.error_too_long_unknown, limit, megabytes)
            }

            // Record the length so the library row stops claiming the file is
            // ready to analyse; it never will be, on this device.
            if (tooLong.durationSec > 0) {
                withContext(Dispatchers.IO) {
                    store.setDuration(songId, tooLong.durationSec.toDouble())
                }
            }
        } catch (outOfMemory: OutOfMemoryError) {
            // The duration guard is arithmetic on a measured constant, so it can
            // still be wrong for a file whose real length differs from its
            // header, or on a device that shares RAM with something heavy. An
            // `Error` is not caught by `catch (Throwable)` callers expecting an
            // `Exception`, so it is named here rather than left to kill the app.
            error = resources.getString(
                R.string.error_out_of_memory,
                formatTime(maxSeconds.toDouble()),
            )
        } catch (failure: Throwable) {
            error = failure.message ?: resources.getString(R.string.error_analysis_failed)
        } finally {
            analyzing = false
        }
    }

    LaunchedEffect(analyzing) {
        elapsed = 0
        while (analyzing) {
            delay(1000)
            elapsed++
        }
    }

    // Re-arrange whenever a control moves. Transpose 0 with everything else at
    // its default is the cached report itself.
    LaunchedEffect(baseJson, transpose, capo, simplify, onBass) {
        val base = baseJson ?: return@LaunchedEffect
        val untouched = transpose == 0 && capo == 0 && !simplify && onBass
        val json = if (untouched) {
            base
        } else {
            withContext(Dispatchers.Default) {
                runCatching { Engine.arrange(base, transpose, capo, simplify, onBass) }.getOrNull()
            }
        }
        if (json != null) {
            report = runCatching { Report.parse(json) }.getOrNull()
        }
    }

    // Prepare playback once there is a report to play along to. Not a moment
    // earlier: during an analysis the decoder is already busy with the same
    // file, and a prepared player is a player something can start.
    //
    // `reloadKey` is part of the key because a re-analysis resets `prepared`
    // but keeps the same URI; without it the player would stay unprepared
    // until the screen is reopened.
    val ready = report != null
    LaunchedEffect(song?.uri, reloadKey, ready) {
        val uriText = song?.uri ?: return@LaunchedEffect
        prepared = false
        playing = false
        pitchUnsupported = false
        if (!ready) {
            // A re-analysis takes the chart away, so nothing should still be
            // playing over it.
            withContext(Dispatchers.IO) { runCatching { player.reset() } }
            pitch.reset()
            return@LaunchedEffect
        }
        positionSec = 0f
        playbackError = null
        // `reset` drops the pitch with the source, so the player is back at its
        // own default before anything is pushed.
        pitch.reset()

        val outcome = withContext(Dispatchers.IO) {
            runCatching {
                player.reset()
                // `reset` returns the player to its idle state, so the audio
                // attributes have to be set again for every source.
                player.setAudioAttributes(
                    AudioAttributes.Builder()
                        .setUsage(AudioAttributes.USAGE_MEDIA)
                        .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                        .build(),
                )
                player.setDataSource(context, uriText.toUri())
                player.prepare()
                player.duration
            }
        }

        outcome
            .onSuccess { millis ->
                prepared = true
                // The container's duration is more reliable than the analysed
                // one, which stops at the last decoded frame.
                if (millis > 0) durationSec = millis / 1000f
            }
            .onFailure { failure ->
                playbackError = resources.getString(
                    R.string.error_playback,
                    failure.message ?: failure.toString(),
                )
            }
    }

    // Transpose moves the recording too, so the chart and the audio stay in the
    // same key. The capo does not: the player's own capo already transposes.
    //
    // `PlaybackParams.pitch` is a resampling-free time-stretch, so the tempo is
    // unchanged. It is not available on every device and not for every codec;
    // when it is refused the chart still transposes and the player says so,
    // rather than failing silently.
    //
    // Only pushed while the song is playing: a transpose chosen while paused is
    // applied by `togglePlayback` just before the start, so the player is never
    // touched while it sits idle.
    LaunchedEffect(playing, transpose) {
        if (!prepared || !playing) return@LaunchedEffect
        // Whether the change itself interrupts playback, not whether the player
        // happens to be idle: a song that has just reached its end is idle too,
        // and restarting it from the top would be the same surprise as before.
        val wasPlaying = runCatching { player.isPlaying }.getOrDefault(false)
        if (pitch.applied == transpose) return@LaunchedEffect
        pitch.apply(transpose, running = wasPlaying)
        pitchUnsupported = pitch.unsupported
        if (wasPlaying) runCatching { player.start() }
    }

    LaunchedEffect(playing, prepared) {
        if (!prepared) return@LaunchedEffect
        while (playing) {
            positionSec = player.currentPosition / 1000f
            delay(100)
        }
    }

    val segmentIndex = report?.segmentIndexAt(positionSec.toDouble()) ?: -1
    val currentSegment: Segment? = report?.segments?.getOrNull(segmentIndex)

    val togglePlayback = {
        if (prepared) {
            if (playing) {
                runCatching { player.pause() }
                playing = false
            } else {
                // The pitch has to be in place before the first sound comes
                // out. Pushing it may start the player, which is exactly what
                // is wanted here.
                pitch.apply(transpose, running = false, starting = true)
                pitchUnsupported = pitch.unsupported
                val started = runCatching { player.start() }
                playing = started.isSuccess
                playbackError = if (started.isFailure) {
                    resources.getString(R.string.error_playback_start)
                } else {
                    null
                }
            }
        }
    }
    val seekTo: (Double) -> Unit = { seconds ->
        if (prepared) {
            val millis = (seconds.coerceIn(0.0, durationSec.toDouble()) * 1000).toInt()
            player.seekTo(millis)
            positionSec = millis / 1000f
        }
    }

    Scaffold(
        topBar = {
            TopAppBar(
                title = {
                    Column {
                        Text(
                            song?.title ?: stringResource(R.string.untitled_song),
                            style = MaterialTheme.typography.titleMedium,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        report?.let {
                            Text(
                                stringResource(
                                    R.string.subtitle_chords_duration,
                                    it.segments.count { segment -> segment.displayName != "N.C." },
                                    formatTime(it.durationSec),
                                ),
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = stringResource(R.string.cd_back))
                    }
                },
                actions = {
                    if (report != null) {
                        IconButton(onClick = { showSheet = true }) {
                            Icon(Icons.Filled.Settings, contentDescription = stringResource(R.string.cd_display))
                        }
                    }
                },
                colors = TopAppBarDefaults.topAppBarColors(
                    containerColor = MaterialTheme.colorScheme.surface,
                ),
            )
        },
        bottomBar = {
            if (report != null) {
                PlayerBar(
                    playing = playing,
                    prepared = prepared,
                    position = positionSec,
                    duration = durationSec,
                    errorText = playbackError,
                    pitchUnsupported = pitchUnsupported && transpose != 0,
                    onToggle = togglePlayback,
                    onSeek = { seekTo(it.toDouble()) },
                )
            }
        },
    ) { padding ->
        Column(
            Modifier
                .fillMaxSize()
                .padding(padding),
        ) {
            when {
                analyzing -> AnalysisProgress(elapsed)

                report == null && error != null -> ErrorState(
                    message = error!!,
                    onRetry = { reloadKey++ },
                    onBack = onBack,
                )

                report != null -> {
                    val loaded = report!!
                    CurrentChordCard(
                        segment = currentSegment,
                        index = segmentIndex,
                        report = loaded,
                        capo = capo,
                    )
                    ChordChart(
                        report = loaded,
                        currentIndex = segmentIndex,
                        playing = playing,
                        onSeek = seekTo,
                    )
                    HorizontalDivider()
                    ChordList(
                        report = loaded,
                        currentIndex = segmentIndex,
                        playing = playing,
                        onSeek = seekTo,
                        modifier = Modifier.weight(1f),
                    )
                }
            }
        }
    }

    if (showSheet) {
        ArrangementSheet(
            transpose = transpose,
            capo = capo,
            simplify = simplify,
            onBass = onBass,
            onTranspose = { transpose = it },
            onCapo = { capo = it },
            onSimplify = { simplify = it },
            onOnBass = { onBass = it },
            onReanalyze = {
                scope.launch {
                    withContext(Dispatchers.IO) { store.clearAnalysis(songId) }
                    baseJson = null
                    report = null
                    reloadKey++
                }
            },
            onDismiss = { showSheet = false },
        )
    }
}

@Composable
private fun CurrentChordCard(
    segment: Segment?,
    index: Int,
    report: Report,
    capo: Int,
) {
    Card(
        modifier = Modifier
            .fillMaxWidth()
            .padding(start = 16.dp, end = 16.dp, top = 12.dp),
        colors = CardDefaults.cardColors(
            containerColor = MaterialTheme.colorScheme.surfaceContainer,
        ),
    ) {
        Row(
            Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                Text(
                    segment?.displayName ?: stringResource(R.string.placeholder_dash),
                    style = MaterialTheme.typography.displaySmall,
                    fontWeight = FontWeight.Bold,
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    if (segment == null) {
                        stringResource(R.string.placeholder_dash)
                    } else {
                        stringResource(
                            R.string.chord_of_total,
                            index + 1,
                            report.segments.size,
                            formatTime(segment.startSec),
                            formatTime(segment.endSec),
                        )
                    },
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                if (segment != null && segment.typeSource == "nearest") {
                    Text(
                        stringResource(R.string.nearest_estimate, segment.rawLabel),
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
            ChordDiagramStrip(
                diagram = segment?.let { report.diagramFor(it) },
                capo = capo,
                modifier = Modifier.width(176.dp),
            )
        }
    }
}

/** How wide one second of audio is in the chart, in dp. */
private const val SECONDS_TO_DP = 24f

/** Short chords still need room for a name and a duration. */
private val MIN_CHORD_WIDTH = 56.dp

/** A held chord should not push everything else off the screen. */
private val MAX_CHORD_WIDTH = 220.dp

@Composable
private fun ChordChart(
    report: Report,
    currentIndex: Int,
    playing: Boolean,
    onSeek: (Double) -> Unit,
) {
    val listState = rememberLazyListState()
    LaunchedEffect(currentIndex, playing) {
        if (playing && currentIndex >= 0) {
            listState.animateScrollToItem(currentIndex)
        }
    }

    LazyRow(
        state = listState,
        contentPadding = PaddingValues(horizontal = 16.dp, vertical = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        itemsIndexed(report.segments) { index, segment ->
            val isCurrent = index == currentIndex
            val width = (segment.durationSec.toFloat() * SECONDS_TO_DP).dp
                .coerceIn(MIN_CHORD_WIDTH, MAX_CHORD_WIDTH)
            Column(
                Modifier
                    .width(width)
                    .height(64.dp)
                    .clip(RoundedCornerShape(10.dp))
                    .background(
                        if (isCurrent) {
                            MaterialTheme.colorScheme.primaryContainer
                        } else {
                            MaterialTheme.colorScheme.surfaceContainer
                        },
                    )
                    .clickable { onSeek(segment.startSec) }
                    .padding(horizontal = 4.dp, vertical = 6.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Center,
            ) {
                Text(
                    segment.displayName,
                    style = MaterialTheme.typography.titleSmall,
                    fontWeight = if (isCurrent) FontWeight.Bold else FontWeight.Normal,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    stringResource(R.string.chord_duration, formatSeconds(segment.durationSec)),
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                )
            }
        }
    }
}

@Composable
private fun ChordList(
    report: Report,
    currentIndex: Int,
    playing: Boolean,
    onSeek: (Double) -> Unit,
    modifier: Modifier = Modifier,
) {
    val listState = rememberLazyListState()
    LaunchedEffect(currentIndex, playing) {
        if (playing && currentIndex >= 0) listState.animateScrollToItem(currentIndex)
    }

    LazyColumn(
        modifier = modifier,
        state = listState,
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 16.dp),
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        itemsIndexed(report.segments) { index, segment ->
            val isCurrent = index == currentIndex
            Row(
                Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(8.dp))
                    .background(
                        if (isCurrent) MaterialTheme.colorScheme.primaryContainer else Color.Transparent,
                    )
                    .clickable { onSeek(segment.startSec) }
                    .padding(horizontal = 8.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    "%02d".format(index + 1),
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.width(30.dp),
                )
                Text(
                    formatTime(segment.startSec),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.width(52.dp),
                )
                Text(
                    segment.displayName,
                    style = MaterialTheme.typography.bodyLarge,
                    fontWeight = if (isCurrent) FontWeight.SemiBold else FontWeight.Normal,
                    modifier = Modifier.weight(1f),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    stringResource(R.string.chord_duration, formatSeconds(segment.durationSec)),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }
}

@Composable
private fun PlayerBar(
    playing: Boolean,
    prepared: Boolean,
    position: Float,
    duration: Float,
    errorText: String?,
    pitchUnsupported: Boolean,
    onToggle: () -> Unit,
    onSeek: (Float) -> Unit,
) {
    var dragging by remember { mutableStateOf<Float?>(null) }

    Surface(tonalElevation = 3.dp) {
        Column {
            Row(
                Modifier
                    .fillMaxWidth()
                    .padding(start = 12.dp, end = 16.dp, top = 8.dp, bottom = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                FilledIconButton(
                    onClick = onToggle,
                    enabled = prepared,
                    modifier = Modifier.size(44.dp),
                ) {
                    if (playing) PauseGlyph() else Icon(Icons.Filled.PlayArrow, contentDescription = stringResource(R.string.cd_play))
                }
                if (errorText != null) {
                    Text(
                        errorText,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.error,
                        modifier = Modifier.padding(horizontal = 8.dp),
                    )
                } else {
                    Text(
                        formatTime((dragging ?: position).toDouble()),
                        style = MaterialTheme.typography.labelSmall,
                        modifier = Modifier.padding(horizontal = 8.dp),
                    )
                    Slider(
                        value = (dragging ?: position).coerceIn(0f, duration.coerceAtLeast(1f)),
                        onValueChange = { dragging = it },
                        onValueChangeFinished = {
                            dragging?.let(onSeek)
                            dragging = null
                        },
                        valueRange = 0f..duration.coerceAtLeast(1f),
                        modifier = Modifier.weight(1f),
                        enabled = prepared,
                    )
                    Text(
                        formatTime(duration.toDouble()),
                        style = MaterialTheme.typography.labelSmall,
                        modifier = Modifier.padding(start = 8.dp),
                    )
                }
            }
            if (pitchUnsupported) {
                Text(
                    stringResource(R.string.pitch_unsupported),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(start = 16.dp, end = 16.dp, bottom = 8.dp),
                )
            }
        }
    }
}

@Composable
private fun PauseGlyph() {
    val color = LocalContentColor.current
    Canvas(Modifier.size(14.dp)) {
        val width = size.width * 0.3f
        val gap = size.width * 0.18f
        drawRoundRect(
            color = color,
            topLeft = Offset(0f, 0f),
            size = Size(width, size.height),
            cornerRadius = CornerRadius(1.5f, 1.5f),
        )
        drawRoundRect(
            color = color,
            topLeft = Offset(width + gap, 0f),
            size = Size(width, size.height),
            cornerRadius = CornerRadius(1.5f, 1.5f),
        )
    }
}

@Composable
private fun AnalysisProgress(elapsed: Int) {
    Column(
        Modifier
            .fillMaxSize()
            .padding(32.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        CircularProgressIndicator()
        Spacer(Modifier.height(20.dp))
        Text(stringResource(R.string.analyzing_title), style = MaterialTheme.typography.titleMedium)
        Spacer(Modifier.height(4.dp))
        Text(
            stringResource(R.string.analyzing_elapsed, elapsed),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Spacer(Modifier.height(16.dp))
        Text(
            stringResource(R.string.analyzing_body),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            textAlign = TextAlign.Center,
        )
    }
}

@Composable
private fun ErrorState(message: String, onRetry: () -> Unit, onBack: () -> Unit) {
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        Column(
            Modifier.padding(32.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Text(stringResource(R.string.error_title), style = MaterialTheme.typography.titleLarge)
            Spacer(Modifier.height(8.dp))
            Text(
                message,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.error,
                textAlign = TextAlign.Center,
            )
            Spacer(Modifier.height(20.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Button(onClick = onRetry) { Text(stringResource(R.string.action_retry)) }
                TextButton(onClick = onBack) { Text(stringResource(R.string.action_back)) }
            }
        }
    }
}
