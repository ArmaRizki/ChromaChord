package id.chromachord.ui

import android.media.AudioAttributes
import android.media.MediaPlayer
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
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
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material3.AlertDialog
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
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameMillis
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
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.core.net.toUri
import id.chromachord.R
import id.chromachord.analysis.AudioBudget
import id.chromachord.analysis.ChordDraft
import id.chromachord.analysis.Engine
import id.chromachord.analysis.Report
import id.chromachord.analysis.ReportEdit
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
    var editingIndex by remember { mutableIntStateOf(-1) }
    var editSnapshot by remember { mutableStateOf<String?>(null) }
    var simplifyBeforeEdit by remember { mutableStateOf(false) }
    var confirmReanalyze by remember { mutableStateOf(false) }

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

    // The chart follows the audio, not a 100 ms timer: the timer made the
    // playhead stutter and the chord highlight arrive late. Reading the player
    // every third frame (~30 Hz) is smooth enough for a bar and keeps the
    // binder traffic low. The effect restarts when playback stops, which is how
    // the loop ends.
    LaunchedEffect(playing, prepared) {
        if (!prepared || !playing) return@LaunchedEffect
        var lastRead = 0L
        while (true) {
            withFrameMillis { frameTime ->
                if (frameTime - lastRead >= POSITION_READ_MS) {
                    lastRead = frameTime
                    positionSec = player.currentPosition / 1000f
                }
            }
        }
    }

    val segmentIndex by remember(report) {
        derivedStateOf { report?.segmentIndexAt(positionSec.toDouble()) ?: -1 }
    }
    val currentSegment: Segment? = report?.segments?.getOrNull(segmentIndex)
    val pulse = rememberChordPulse(active = playing && currentSegment != null)
    val position: () -> Double = { positionSec.toDouble() }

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

    // Hand edits rewrite the cached report; the engine then rebuilds the guitar
    // diagrams, which are derived from the segments. A diagram is matched by
    // root, type and bass, so a stale one would win over the new chord.
    suspend fun regenerate(raw: String): String? = withContext(Dispatchers.Default) {
        runCatching { Engine.arrange(raw, 0, 0, false, true) }.getOrNull()
    }

    val editedCount = report?.segments?.count { it.typeSource == "manual" } ?: 0

    val openEditor: (Int) -> Unit = { index ->
        val loaded = report
        if (loaded != null && index in loaded.segments.indices) {
            // The picker offers the real types; simple mode would collapse the
            // one the user just chose back to a triad. Cancelling puts the
            // switch back where it was.
            simplifyBeforeEdit = simplify
            if (simplify) simplify = false
            editSnapshot = baseJson
            editingIndex = index
        }
    }

    // Cancel restores the report as it was when the sheet opened, which also
    // undoes a split made from inside it.
    val closeEditor: () -> Unit = {
        editSnapshot?.let { baseJson = it }
        simplify = simplifyBeforeEdit
        editSnapshot = null
        editingIndex = -1
    }

    val saveDraft: (ChordDraft) -> Unit = { draft ->
        val base = baseJson
        val index = editingIndex
        editSnapshot = null
        editingIndex = -1
        if (base != null && index >= 0) {
            scope.launch {
                val raw = withContext(Dispatchers.Default) {
                    runCatching {
                        ReportEdit.edit(base, index, draft, transpose - capo)
                    }.getOrNull()
                }
                val ready = raw?.let { regenerate(it) }
                if (ready != null) {
                    baseJson = ready
                    withContext(Dispatchers.IO) {
                        runCatching {
                            Report.parse(ready).let {
                                store.saveEditedReport(songId, it.preview(), ready)
                            }
                        }
                    }
                }
            }
        }
    }

    val splitHere: () -> Unit = {
        val base = baseJson
        val index = editingIndex
        val segment = report?.segments?.getOrNull(index)
        if (base != null && index >= 0 && segment != null) {
            val point = ReportEdit.splitPoint(
                segment.startSec,
                segment.endSec,
                positionSec.toDouble(),
            )
            val raw = point?.let { ReportEdit.split(base, index, it) }
            if (raw != null) {
                scope.launch {
                    val ready = regenerate(raw)
                    if (ready != null) {
                        baseJson = ready
                        // The sheet follows the new right-hand chord, whose
                        // editor the user is about to fill in.
                        editingIndex = index + 1
                    }
                }
            }
        }
    }

    val mergePrevious: () -> Unit = {
        val base = baseJson
        val index = editingIndex
        val raw = if (base != null && index > 0) {
            ReportEdit.mergeWithPrevious(base, index)
        } else {
            null
        }
        if (raw != null) {
            scope.launch {
                val ready = regenerate(raw)
                if (ready != null) {
                    baseJson = ready
                    editingIndex = index - 1
                }
            }
        }
    }

    val reanalyze: () -> Unit = {
        scope.launch {
            withContext(Dispatchers.IO) { store.clearAnalysis(songId) }
            baseJson = null
            report = null
            editingIndex = -1
            editSnapshot = null
            reloadKey++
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
                        if (currentSegment != null) {
                            IconButton(onClick = { openEditor(segmentIndex) }) {
                                Icon(
                                    Icons.Filled.Edit,
                                    contentDescription = stringResource(R.string.cd_edit_chord),
                                )
                            }
                        }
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
                        playing = playing,
                        pulse = pulse,
                        position = position,
                        onEdit = if (currentSegment != null) {
                            { openEditor(segmentIndex) }
                        } else {
                            null
                        },
                    )
                    ChordChart(
                        report = loaded,
                        currentIndex = segmentIndex,
                        playing = playing,
                        pulse = pulse,
                        position = position,
                        onSeek = seekTo,
                        onEdit = openEditor,
                    )
                    HorizontalDivider()
                    ChordList(
                        report = loaded,
                        currentIndex = segmentIndex,
                        playing = playing,
                        position = position,
                        onSeek = seekTo,
                        onEdit = openEditor,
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
                showSheet = false
                // A hand edit is the only thing a re-analysis destroys, so it is
                // the only case that asks first.
                if (editedCount > 0) confirmReanalyze = true else reanalyze()
            },
            onDismiss = { showSheet = false },
        )
    }

    if (confirmReanalyze) {
        AlertDialog(
            onDismissRequest = { confirmReanalyze = false },
            title = { Text(stringResource(R.string.reanalyze_edits_title)) },
            text = { Text(stringResource(R.string.reanalyze_edits_message)) },
            confirmButton = {
                TextButton(
                    onClick = {
                        confirmReanalyze = false
                        reanalyze()
                    },
                ) {
                    Text(stringResource(R.string.action_continue))
                }
            },
            dismissButton = {
                TextButton(onClick = { confirmReanalyze = false }) {
                    Text(stringResource(R.string.action_cancel))
                }
            },
        )
    }

    val editSegment = report?.segments?.getOrNull(editingIndex)
    if (editingIndex >= 0 && editSegment != null && report != null) {
        ChordEditSheet(
            segment = editSegment,
            index = editingIndex,
            total = report!!.segments.size,
            isManual = editSegment.typeSource == "manual",
            canSplit = ReportEdit.splitPoint(
                editSegment.startSec,
                editSegment.endSec,
                positionSec.toDouble(),
            ) != null,
            canMerge = editingIndex > 0,
            onSave = saveDraft,
            onSplit = splitHere,
            onMerge = mergePrevious,
            onDismiss = closeEditor,
        )
    }
}

@Composable
private fun CurrentChordCard(
    segment: Segment?,
    index: Int,
    report: Report,
    capo: Int,
    playing: Boolean,
    pulse: () -> Float,
    position: () -> Double,
    onEdit: (() -> Unit)?,
) {
    val corner = 12.dp
    val glowing = playing && segment != null
    Card(
        modifier = Modifier
            .fillMaxWidth()
            .padding(start = 16.dp, end = 16.dp, top = 12.dp)
            .then(
                if (glowing) {
                    Modifier.chordGlow(corner, MaterialTheme.colorScheme.primary, pulse)
                } else {
                    Modifier
                },
            ),
        shape = RoundedCornerShape(corner),
        colors = CardDefaults.cardColors(
            containerColor = MaterialTheme.colorScheme.surfaceContainer,
        ),
    ) {
        Column {
            Row(
                Modifier
                    .fillMaxWidth()
                    .padding(start = 16.dp, end = 4.dp, top = 16.dp, bottom = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(
                    Modifier
                        .weight(1f)
                        .padding(end = 8.dp),
                ) {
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
                    if (segment != null) {
                        RemainingTime(segment.endSec, position)
                    }
                    if (segment != null && segment.typeSource == "nearest") {
                        Text(
                            stringResource(R.string.nearest_estimate, segment.rawLabel),
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                    if (segment != null && segment.typeSource == "manual") {
                        Text(
                            stringResource(R.string.manual_edit),
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.primary,
                        )
                    }
                }
                ChordDiagramStrip(
                    diagram = segment?.let { report.diagramFor(it) },
                    capo = capo,
                    modifier = Modifier.width(156.dp),
                )
                if (onEdit != null) {
                    IconButton(onClick = onEdit, modifier = Modifier.size(40.dp)) {
                        Icon(
                            Icons.Filled.Edit,
                            contentDescription = stringResource(R.string.cd_edit_chord),
                            tint = MaterialTheme.colorScheme.primary,
                        )
                    }
                }
            }
            if (segment != null) {
                ChordProgressBar(
                    progress = { segment.progressAt(position()) },
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(start = 16.dp, end = 16.dp, bottom = 14.dp),
                    height = 4.dp,
                )
            }
        }
    }
}

/**
 * The seconds left in this chord, refreshed only when the printed value changes.
 *
 * The clock is read inside this child, so the playback position never
 * recomposes the card and its diagram. The value is quantised the way
 * [formatSeconds] rounds, so a tenth that would print the same does not start a
 * recomposition either.
 */
@Composable
private fun RemainingTime(endSec: Double, position: () -> Double) {
    val tenths by remember(endSec) {
        derivedStateOf {
            val left = (endSec - position()).coerceAtLeast(0.0)
            if (left < 10.0) (left * 10).toInt() else left.toInt() * 10
        }
    }
    Text(
        stringResource(R.string.remaining_seconds, formatSeconds(tenths / 10.0)),
        style = MaterialTheme.typography.labelSmall,
        color = MaterialTheme.colorScheme.primary,
    )
}

/** How often the playhead is read from the player while it runs, in ms. */
private const val POSITION_READ_MS = 33L

/** How wide one second of audio is in the chart, in dp. */
private const val SECONDS_TO_DP = 24f

/** Short chords still need room for a name and a duration. */
private val MIN_CHORD_WIDTH = 56.dp

/** A held chord should not push everything else off the screen. */
private val MAX_CHORD_WIDTH = 220.dp

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun ChordChart(
    report: Report,
    currentIndex: Int,
    playing: Boolean,
    pulse: () -> Float,
    position: () -> Double,
    onSeek: (Double) -> Unit,
    onEdit: (Int) -> Unit,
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
            val shape = RoundedCornerShape(10.dp)
            Box(
                Modifier
                    .width(width)
                    .height(64.dp)
                    .clip(shape)
                    .background(
                        if (isCurrent) {
                            MaterialTheme.colorScheme.primaryContainer
                        } else {
                            MaterialTheme.colorScheme.surfaceContainer
                        },
                    )
                    .then(
                        if (isCurrent && playing) {
                            Modifier.chordGlow(10.dp, MaterialTheme.colorScheme.primary, pulse)
                        } else {
                            Modifier
                        },
                    )
                    // A tap seeks, a long press edits. The block is too small to
                    // carry an edit button of its own.
                    .combinedClickable(
                        onClick = { onSeek(segment.startSec) },
                        onLongClick = { onEdit(index) },
                    ),
            ) {
                Column(
                    Modifier
                        .fillMaxSize()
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
                if (isCurrent) {
                    ChordProgressBar(
                        progress = { segment.progressAt(position()) },
                        modifier = Modifier
                            .align(Alignment.BottomCenter)
                            .fillMaxWidth(),
                        height = 3.dp,
                    )
                }
            }
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun ChordList(
    report: Report,
    currentIndex: Int,
    playing: Boolean,
    position: () -> Double,
    onSeek: (Double) -> Unit,
    onEdit: (Int) -> Unit,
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
            Column(
                Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(8.dp))
                    .background(
                        if (isCurrent) MaterialTheme.colorScheme.primaryContainer else Color.Transparent,
                    ),
            ) {
                Row(
                    Modifier
                        .fillMaxWidth()
                        .combinedClickable(
                            onClick = { onSeek(segment.startSec) },
                            onLongClick = { onEdit(index) },
                        )
                        .padding(start = 8.dp, end = 4.dp, top = 8.dp, bottom = 8.dp),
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
                    if (segment.typeSource == "manual") ManualMarker()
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
                    IconButton(
                        onClick = { onEdit(index) },
                        modifier = Modifier.size(36.dp),
                    ) {
                        Icon(
                            Icons.Filled.Edit,
                            contentDescription = stringResource(R.string.cd_edit_chord),
                            modifier = Modifier.size(16.dp),
                            tint = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
                // The slot is always reserved so a row does not grow and shrink
                // as the playhead moves through the list.
                Box(
                    Modifier
                        .fillMaxWidth()
                        .height(10.dp)
                        .padding(horizontal = 8.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    if (isCurrent) {
                        // In the list the bar marks the position but does not
                        // glow: one bright thing at a time is enough.
                        ChordProgressBar(
                            progress = { segment.progressAt(position()) },
                            modifier = Modifier.fillMaxWidth(),
                            height = 2.dp,
                            glow = false,
                        )
                    }
                }
            }
        }
    }
}

/** A dot that marks a chord set by hand rather than by the engine. */
@Composable
private fun ManualMarker() {
    val label = stringResource(R.string.manual_edit)
    Box(
        Modifier
            .padding(end = 6.dp)
            .size(6.dp)
            .clip(CircleShape)
            .background(MaterialTheme.colorScheme.primary)
            .semantics { contentDescription = label },
    )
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
