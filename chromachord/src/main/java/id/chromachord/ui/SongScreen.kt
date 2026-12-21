package id.chromachord.ui

import android.media.AudioAttributes
import android.media.MediaPlayer
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.ArrowDropDown
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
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
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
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
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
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
import id.chromachord.audio.AudioDecodeException
import id.chromachord.audio.AudioTooLongException
import id.chromachord.audio.ChordNotes
import id.chromachord.audio.ChordPreviewPlayer
import id.chromachord.audio.PcmDecoder
import id.chromachord.audio.PlaybackParams
import id.chromachord.data.Song
import id.chromachord.data.SongStore
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.util.Locale

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SongScreen(store: SongStore, settings: SettingsState, songId: Long, onBack: () -> Unit) {
    val context = LocalContext.current
    // `resources` rather than `context.getString`: the analysis coroutine runs
    // off the composition, and lint flags pulling resource values through the
    // context when a Resources handle is available.
    val resources = LocalResources.current
    val scope = rememberCoroutineScope()
    val progressState = remember(scope) { AnalysisProgressState(scope) }
    val analysisProgress by progressState.progress.collectAsState()

    var song by remember { mutableStateOf<Song?>(null) }
    var baseJson by remember { mutableStateOf<String?>(null) }
    var report by remember { mutableStateOf<Report?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    var analyzing by remember { mutableStateOf(false) }
    var previewIndex by remember { mutableStateOf<Int?>(null) }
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
    var simplify by rememberSaveable { mutableStateOf(settings.defaultSimplify) }
    var onBass by rememberSaveable { mutableStateOf(settings.defaultOnBass) }

    var positionSec by remember { mutableFloatStateOf(0f) }
    var durationSec by remember { mutableFloatStateOf(0f) }
    var playing by remember { mutableStateOf(false) }
    // True once a song has played to its end. Keeps the screen's onDispose
    // from saving the end position after completion reset it to zero.
    var finished by remember { mutableStateOf(false) }
    var prepared by remember { mutableStateOf(false) }
    var playbackError by remember { mutableStateOf<String?>(null) }
    var transposeUnsupported by remember { mutableStateOf(false) }
    var speedUnsupported by remember { mutableStateOf(false) }
    var speed by rememberSaveable { mutableFloatStateOf(1f) }

    // Keep the screen on without a wake lock: the window flag is enough while
    // this activity is in front, and it is restored when leaving the screen.
    val view = LocalView.current
    val keepScreenOn = when (settings.keepAwakeMode) {
        KeepAwakeMode.SONG_SCREEN -> true
        KeepAwakeMode.PLAYING -> playing
        KeepAwakeMode.OFF -> false
    }
    DisposableEffect(view) {
        val previous = view.keepScreenOn
        onDispose { view.keepScreenOn = previous }
    }
    SideEffect { view.keepScreenOn = keepScreenOn }

    // The loop the user picked, in song seconds. A range rather than a chord: a
    // riff is usually three or four chords long.
    var loop by rememberSaveable(stateSaver = LoopRangeSaver) { mutableStateOf<LoopRange?>(null) }
    var pickingLoop by rememberSaveable { mutableStateOf(false) }
    // The chord a pick started from; -1 until one is chosen.
    var loopAnchor by rememberSaveable { mutableIntStateOf(-1) }

    val player = remember { MediaPlayer() }
    val chordPreview = remember { ChordPreviewPlayer { index -> previewIndex = index } }
    DisposableEffect(chordPreview) {
        onDispose { chordPreview.release() }
    }
    // Owns the rule that the player is never touched while it sits idle. See
    // `PlaybackParams` for the autoplay it prevents.
    val params = remember {
        PlaybackParams(
            setPitch = { factor ->
                val current = player.playbackParams
                current.pitch = factor
                player.playbackParams = current
            },
            setSpeed = { value ->
                // Read the params back first: a fresh object would reset the
                // pitch that is already in place.
                val current = player.playbackParams
                current.speed = value
                player.playbackParams = current
            },
        )
    }

    val loopNow = rememberUpdatedState(loop)
    val preparedNow = rememberUpdatedState(prepared)
    val finishedNow = rememberUpdatedState(finished)
    val songIdNow = rememberUpdatedState(songId)
    val resumeEnabledNow = rememberUpdatedState(settings.resumePosition)
    DisposableEffect(Unit) {
        // The callback fires on the thread that created the player, which is
        // the main thread here, so it may touch Compose state.
        player.setOnCompletionListener {
            val range = loopNow.value
            if (range != null) {
                // The frame loop normally wraps a moment before the end; this
                // catches the case where the file ends inside the range.
                runCatching {
                    player.seekTo((range.startSec * 1000).toInt())
                    player.start()
                }
                positionSec = range.startSec.toFloat()
                finished = false
            } else {
                playing = false
                finished = true
                positionSec = 0f
                // A finished song starts from the top next time, not from the
                // last frame it played. Written now rather than in a
                // coroutine, so leaving the screen immediately cannot cancel
                // the reset and keep the old end position.
                runCatching { store.setLastPosition(songIdNow.value, 0L) }
            }
        }
        onDispose {
            // The composition may be going away, so the scope above could be
            // cancelled before a coroutine runs; this one small update is
            // written directly, before the player is released.
            if (
                resumeEnabledNow.value &&
                preparedNow.value &&
                !finishedNow.value
            ) {
                val durationMs = runCatching { player.duration }.getOrDefault(0)
                val ms = runCatching { player.currentPosition }.getOrDefault(0)
                val nearEnd = durationMs > 0 && ms >= durationMs - 1000
                if (ms > 0 && !nearEnd) {
                    runCatching { store.setLastPosition(songIdNow.value, ms.toLong()) }
                }
            }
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
        chordPreview.stop()
        progressState.reset()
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
                PcmDecoder.decode(context, loaded.uri.toUri(), maxSeconds) { fraction ->
                    progressState.onDecode(fraction)
                }
            }
            progressState.setAudioDuration(
                pcm.count.toDouble() / pcm.channels / pcm.sampleRate,
            )
            progressState.onDecode(1f)
            val json = withContext(Dispatchers.IO) {
                Engine.analyze(
                    context,
                    pcm.samples,
                    pcm.count,
                    pcm.sampleRate,
                    pcm.channels,
                ) { stage, fraction ->
                    progressState.onNative(stage, fraction)
                }
            }
            val parsed = Report.parse(json)
            withContext(Dispatchers.IO) {
                store.saveAnalysis(songId, parsed.durationSec, parsed.preview(), json)
            }
            song = withContext(Dispatchers.IO) { store.get(songId) }
            baseJson = json
            report = parsed
            durationSec = parsed.durationSec.toFloat()
            progressState.finish()
        } catch (tooLong: AudioTooLongException) {
            // Say the limit, not just "too long": the number comes from this
            // device's RAM, so the same file may be fine on another phone.
            val megabytes = String
                .format(Locale.US, "%.1f", AudioBudget.BYTES_PER_SECOND / 1_000_000.0)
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
        } catch (decode: AudioDecodeException) {
            error = resources.getString(decode.messageRes)
        } catch (failure: Throwable) {
            error = failure.message ?: resources.getString(R.string.error_analysis_failed)
        } finally {
            progressState.stop()
            analyzing = false
        }
    }

    LaunchedEffect(playing) {
        if (playing) chordPreview.stop()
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
        transposeUnsupported = false
        speedUnsupported = false
        if (!ready) {
            // A re-analysis takes the chart away, so nothing should still be
            // playing over it.
            withContext(Dispatchers.IO) { runCatching { player.reset() } }
            params.reset()
            return@LaunchedEffect
        }
        positionSec = 0f
        finished = false
        playbackError = null
        // `reset` drops the pitch and speed with the source, so the player is
        // back at its own defaults before anything is pushed.
        params.reset()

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
                // Put the playhead back where the user left it, but only while
                // paused: opening a song must not start playing by itself. A
                // position in the last second is treated as the end.
                val resumeMs = if (settings.resumePosition) song?.lastPosMs ?: 0L else 0L
                if (millis > 0 && resumeMs > 0 && resumeMs < millis - 1000) {
                    runCatching { player.seekTo(resumeMs.toInt()) }
                    positionSec = resumeMs / 1000f
                }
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
    // Speed changes the tempo without touching the pitch, which is what makes a
    // fast passage followable.
    //
    // `PlaybackParams.pitch` and `.speed` are resampling-free time-stretches. They
    // are not available on every device and not for every codec; when one is
    // refused the chart still works and the player says so, rather than failing
    // silently.
    //
    // Only pushed while the song is playing: a change made while paused is
    // applied by `togglePlayback` just before the start, so the player is never
    // touched while it sits idle.
    LaunchedEffect(playing, transpose, speed) {
        if (!prepared || !playing) return@LaunchedEffect
        if (params.appliedTranspose == transpose && params.appliedSpeed == speed) {
            return@LaunchedEffect
        }
        // Whether the change itself interrupts playback, not whether the player
        // happens to be idle: a song that has just reached its end is idle too,
        // and restarting it from the top would be the same surprise as before.
        val wasPlaying = runCatching { player.isPlaying }.getOrDefault(false)
        params.apply(transpose, speed, running = wasPlaying)
        transposeUnsupported = params.transposeUnsupported
        speedUnsupported = params.speedUnsupported
        if (wasPlaying) runCatching { player.start() }
    }

    // The chart follows the audio, not a 100 ms timer: the timer made the
    // playhead stutter and the chord highlight arrive late. Reading the player
    // every third frame (~30 Hz) is smooth enough for a bar and keeps the
    // binder traffic low.
    //
    // The loop lives here rather than in a timer of its own because the wrap has
    // to happen on the same read that sees the end, or the next chord is heard
    // for a frame before the seek lands.
    LaunchedEffect(playing, prepared, loop) {
        if (!prepared || !playing) return@LaunchedEffect
        var lastRead = 0L
        // After a wrap the player keeps reporting the old position for a few
        // frames while the seek lands; without this it would be asked again.
        var waitingForSeek = false
        while (true) {
            withFrameMillis { frameTime ->
                if (frameTime - lastRead >= POSITION_READ_MS) {
                    lastRead = frameTime
                    val raw = player.currentPosition / 1000.0
                    val wrap = loop?.let { nextLoopPosition(raw, it) }
                    if (wrap == null) {
                        waitingForSeek = false
                        positionSec = raw.toFloat()
                    } else {
                        if (!waitingForSeek) {
                            player.seekTo((wrap * 1000).toInt())
                            waitingForSeek = true
                        }
                        positionSec = wrap.toFloat()
                    }
                }
            }
        }
    }

    // A long song only writes the saved position every few seconds while it
    // plays; pausing, seeking and leaving the screen cover the exact spot.
    LaunchedEffect(playing, prepared) {
        if (!prepared || !playing) return@LaunchedEffect
        while (true) {
            delay(POSITION_SAVE_MS)
            if (settings.resumePosition) {
                val ms = runCatching { player.currentPosition }.getOrDefault(0)
                withContext(Dispatchers.IO) {
                    runCatching { store.setLastPosition(songId, ms.toLong()) }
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

    val seekTo: (Double) -> Unit = { seconds ->
        if (prepared) {
            val millis = (seconds.coerceIn(0.0, durationSec.toDouble()) * 1000).toInt()
            player.seekTo(millis)
            positionSec = millis / 1000f
            finished = false
            if (settings.resumePosition) {
                scope.launch {
                    withContext(Dispatchers.IO) {
                        runCatching { store.setLastPosition(songId, millis.toLong()) }
                    }
                }
            }
        }
    }

    val togglePlayback = {
        if (prepared) {
            if (playing) {
                runCatching { player.pause() }
                playing = false
                if (settings.resumePosition) {
                    val ms = runCatching { player.currentPosition }.getOrDefault(0)
                    scope.launch {
                        withContext(Dispatchers.IO) {
                            runCatching { store.setLastPosition(songId, ms.toLong()) }
                        }
                    }
                }
            } else {
                // Starting from outside the loop would play nothing but the
                // tail of it until the range came round again, so a start while
                // a range is armed jumps to the range's beginning.
                val from = loop?.let { resumePosition(positionSec.toDouble(), it) }
                if (from != null) seekTo(from)
                finished = false
                // Pitch and speed have to be in place before the first sound
                // comes out. Pushing them may start the player, which is
                // exactly what is wanted here.
                params.apply(transpose, speed, running = false, starting = true)
                transposeUnsupported = params.transposeUnsupported
                speedUnsupported = params.speedUnsupported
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

    // A pick starts from the chord under the playhead, so the common case — loop
    // the part that is playing — needs one tap and then a tap on the last chord.
    val toggleLoop: () -> Unit = {
        when {
            pickingLoop -> {
                pickingLoop = false
                loopAnchor = -1
            }

            loop != null -> loop = null

            else -> {
                pickingLoop = true
                loopAnchor = segmentIndex
            }
        }
    }

    val pickChord: (Int) -> Unit = { index ->
        val loaded = report
        if (pickingLoop && loaded != null) {
            if (loopAnchor < 0) {
                loopAnchor = index
            } else {
                val first = loaded.segments.getOrNull(loopAnchor)
                val second = loaded.segments.getOrNull(index)
                if (first != null && second != null) {
                    val range = loopSpan(first, second)
                    loop = range
                    // The band would otherwise sit behind the playhead until the
                    // song came round to it.
                    if (prepared) seekTo(resumePosition(positionSec.toDouble(), range))
                }
                pickingLoop = false
                loopAnchor = -1
            }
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
            // A new analysis has new chord boundaries, so a range picked
            // against the old ones means nothing any more.
            loop = null
            pickingLoop = false
            loopAnchor = -1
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
                            val count = it.segments.count { segment -> !segment.isNoChord }
                            Text(
                                pluralStringResource(
                                    R.plurals.subtitle_chords_duration,
                                    count,
                                    count,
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
                    position = { positionSec },
                    duration = durationSec,
                    loop = loop,
                    pickingLoop = pickingLoop,
                    speed = speed,
                    errorText = playbackError,
                    transposeUnsupported = transposeUnsupported && transpose != 0,
                    speedUnsupported = speedUnsupported && speed != 1f,
                    onToggle = togglePlayback,
                    onSeek = { seekTo(it.toDouble()) },
                    onLoop = toggleLoop,
                    onSpeed = { speed = PlaybackParams.customSpeed(it) },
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
                analyzing -> AnalysisProgressView(analysisProgress)

                report == null && error != null -> ErrorState(
                    message = error!!,
                    onRetry = { reloadKey++ },
                    onBack = onBack,
                )

                report != null -> {
                    val loaded = report!!
                    val anchored = loaded.segments.getOrNull(loopAnchor)
                    CurrentChordCard(
                        segment = currentSegment,
                        index = segmentIndex,
                        report = loaded,
                        capo = capo,
                        playing = playing,
                        pulse = pulse,
                        position = position,
                        onTap = {
                            if (pickingLoop) {
                                if (segmentIndex >= 0) pickChord(segmentIndex)
                            } else {
                                currentSegment?.let { seekTo(it.startSec) }
                            }
                        },
                        onPreview = {
                            if (previewIndex == segmentIndex) {
                                chordPreview.stop()
                            } else {
                                currentSegment?.let { segment ->
                                    chordPreview.play(
                                        segmentIndex,
                                        ChordNotes.forSegment(segment, loaded),
                                    )
                                }
                            }
                        },
                        previewing = previewIndex == segmentIndex,
                        onLongPress = if (pickingLoop || currentSegment == null) {
                            null
                        } else {
                            { openEditor(segmentIndex) }
                        },
                    )
                    if (pickingLoop) {
                        LoopPickBanner(
                            anchorName = anchored?.let { chordLabel(it) },
                            onCancel = toggleLoop,
                        )
                    }
                    HorizontalDivider()
                    ChordList(
                        report = loaded,
                        currentIndex = segmentIndex,
                        playing = playing,
                        position = position,
                        loop = loop,
                        pickingLoop = pickingLoop,
                        onSeek = seekTo,
                        onPick = pickChord,
                        onEdit = openEditor,
                        onPreview = { index ->
                            if (previewIndex == index) {
                                chordPreview.stop()
                            } else {
                                loaded.segments.getOrNull(index)?.let { segment ->
                                    chordPreview.play(
                                        index,
                                        ChordNotes.forSegment(segment, loaded),
                                    )
                                }
                            }
                        },
                        previewingIndex = previewIndex,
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

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun CurrentChordCard(
    segment: Segment?,
    index: Int,
    report: Report,
    capo: Int,
    playing: Boolean,
    pulse: () -> Float,
    position: () -> Double,
    onTap: () -> Unit,
    onPreview: () -> Unit,
    previewing: Boolean,
    onLongPress: (() -> Unit)?,
) {
    val corner = 12.dp
    val glowing = playing && segment != null
    val editLabel = stringResource(R.string.cd_edit_chord)
    Card(
        modifier = Modifier
            .fillMaxWidth()
            .padding(start = 16.dp, end = 16.dp, top = 12.dp)
            .clip(RoundedCornerShape(corner))
            // No edit button on the card: the card is big enough to be the
            // target itself, and a press-and-hold keeps the surface clean.
            .combinedClickable(
                onClickLabel = stringResource(R.string.cd_seek_chord),
                onLongClickLabel = editLabel,
                onLongClick = onLongPress,
                onClick = onTap,
            )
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
                    .padding(start = 16.dp, end = 16.dp, top = 16.dp, bottom = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                val segmentLabel = segment?.let { chordLabel(it) }
                    ?: stringResource(R.string.placeholder_dash)
                Column(
                    Modifier
                        .weight(1f)
                        .padding(end = 12.dp),
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(
                            segmentLabel,
                            style = MaterialTheme.typography.displaySmall,
                            fontWeight = FontWeight.Bold,
                            modifier = Modifier.weight(1f),
                        )
                        if (segment != null && !segment.isNoChord) {
                            IconButton(
                                onClick = onPreview,
                                modifier = Modifier.size(40.dp),
                            ) {
                                Icon(
                                    Icons.Filled.PlayArrow,
                                    contentDescription = if (previewing) {
                                        stringResource(R.string.cd_stop_chord)
                                    } else {
                                        stringResource(R.string.cd_play_chord, segmentLabel)
                                    },
                                    tint = if (previewing) {
                                        MaterialTheme.colorScheme.primary
                                    } else {
                                        MaterialTheme.colorScheme.onSurfaceVariant
                                    },
                                )
                            }
                        }
                    }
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
                    modifier = Modifier.width(176.dp),
                )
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

/** How often the last playback position is saved to disk while playing, in ms. */
private const val POSITION_SAVE_MS = 5_000L

/** One row of the chord list, before it is given a background. */

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun ChordList(
    report: Report,
    currentIndex: Int,
    playing: Boolean,
    position: () -> Double,
    loop: LoopRange?,
    pickingLoop: Boolean,
    onSeek: (Double) -> Unit,
    onPick: (Int) -> Unit,
    onEdit: (Int) -> Unit,
    onPreview: (Int) -> Unit,
    previewingIndex: Int?,
    modifier: Modifier = Modifier,
) {
    val listState = rememberLazyListState()
    LaunchedEffect(currentIndex, playing) {
        if (playing && currentIndex >= 0) listState.animateScrollToItem(currentIndex)
    }
    val seekLabel = stringResource(R.string.cd_seek_chord)
    val pickLabel = stringResource(R.string.cd_pick_chord)
    val editLabel = stringResource(R.string.cd_edit_chord)
    val stopLabel = stringResource(R.string.cd_stop_chord)

    LazyColumn(
        modifier = modifier,
        state = listState,
        contentPadding = PaddingValues(start = 12.dp, end = 12.dp, top = 6.dp, bottom = 16.dp),
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        itemsIndexed(report.segments) { index, segment ->
            val isCurrent = index == currentIndex
            val isPreviewing = index == previewingIndex
            val inLoop = loop != null &&
                segment.startSec < loop.endSec &&
                segment.endSec > loop.startSec
            val label = chordLabel(segment)
            Column(
                Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(10.dp))
                    .background(
                        when {
                            isCurrent -> MaterialTheme.colorScheme.primaryContainer
                            inLoop -> MaterialTheme.colorScheme.primary.copy(alpha = 0.08f)
                            else -> Color.Transparent
                        },
                    ),
            ) {
                Row(
                    Modifier
                        .fillMaxWidth()
                        .combinedClickable(
                            onClickLabel = if (pickingLoop) pickLabel else seekLabel,
                            onLongClickLabel = editLabel,
                            onClick = {
                                if (pickingLoop) onPick(index) else onSeek(segment.startSec)
                            },
                            onLongClick = if (pickingLoop) null else ({ onEdit(index) }),
                        )
                        // Big enough to hit while holding the phone in one hand,
                        // and the number that used to sit here only repeated the
                        // row's place, which nothing else in the app refers to.
                        .padding(start = 10.dp, end = 12.dp, top = 12.dp, bottom = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        formatTime(segment.startSec),
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.width(56.dp),
                    )
                    if (segment.typeSource == "manual") ManualMarker()
                    Text(
                        label,
                        style = MaterialTheme.typography.titleMedium,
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
                    if (!segment.isNoChord) {
                        IconButton(
                            onClick = { onPreview(index) },
                            modifier = Modifier.size(36.dp),
                        ) {
                            Icon(
                                Icons.Filled.PlayArrow,
                                contentDescription = if (isPreviewing) {
                                    stopLabel
                                } else {
                                    stringResource(R.string.cd_play_chord, label)
                                },
                                tint = if (isPreviewing) {
                                    MaterialTheme.colorScheme.primary
                                } else {
                                    MaterialTheme.colorScheme.onSurfaceVariant
                                },
                            )
                        }
                    } else {
                        // Keep the duration column aligned on rows without a
                        // preview button.
                        Spacer(Modifier.size(36.dp))
                    }
                }
                // The slot is always reserved so a row does not grow and shrink
                // as the playhead moves through the list.
                Box(
                    Modifier
                        .fillMaxWidth()
                        .height(10.dp)
                        .padding(horizontal = 10.dp),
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
private fun LoopPickBanner(anchorName: String?, onCancel: () -> Unit) {
    Surface(
        color = MaterialTheme.colorScheme.secondaryContainer,
        shape = RoundedCornerShape(12.dp),
        modifier = Modifier
            .fillMaxWidth()
            .padding(start = 16.dp, end = 16.dp, top = 8.dp),
    ) {
        Row(
            Modifier.padding(start = 14.dp, end = 2.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = if (anchorName == null) {
                    stringResource(R.string.loop_pick_start)
                } else {
                    stringResource(R.string.loop_pick_end, anchorName)
                },
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSecondaryContainer,
                modifier = Modifier
                    .weight(1f)
                    .padding(vertical = 10.dp),
            )
            TextButton(onClick = onCancel) {
                Text(stringResource(R.string.action_cancel))
            }
        }
    }
}

@Composable
private fun PlayerBar(
    playing: Boolean,
    prepared: Boolean,
    position: () -> Float,
    duration: Float,
    loop: LoopRange?,
    pickingLoop: Boolean,
    speed: Float,
    errorText: String?,
    transposeUnsupported: Boolean,
    speedUnsupported: Boolean,
    onToggle: () -> Unit,
    onSeek: (Float) -> Unit,
    onLoop: () -> Unit,
    onSpeed: (Float) -> Unit,
) {
    var dragging by remember { mutableStateOf<Float?>(null) }
    var customSpeedOpen by remember { mutableStateOf(false) }
    // The finger's position while it is down, the player's otherwise. The clock
    // text is derived from this so it is still printed once a second, not once
    // a frame.
    val shown: () -> Float = { dragging ?: position() }
    val clock by remember {
        derivedStateOf { formatTime(shown().toDouble().coerceAtLeast(0.0)) }
    }

    Surface(tonalElevation = 3.dp) {
        // The bar runs edge to edge so its surface sits behind the gesture pill
        // or three-button bar, but the controls stay above the system
        // navigation: the play button is the primary target on this screen and
        // must not share its bottom few dp with the home gesture.
        Column(Modifier.navigationBarsPadding()) {
            SongTimeline(
                position = shown,
                duration = duration,
                loop = loop,
                enabled = prepared && errorText == null,
                contentDescription = stringResource(R.string.cd_timeline),
                onScrub = { dragging = it },
                onSeek = onSeek,
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 12.dp, vertical = 6.dp),
            )
            // Three slots of equal weight, so the play button sits on the middle
            // of the bar no matter how wide the clock or the speed label grow.
            Row(
                Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 12.dp, vertical = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    Modifier.weight(1f),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        clock,
                        style = MaterialTheme.typography.labelMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        maxLines = 1,
                        modifier = Modifier.width(46.dp),
                    )
                    LoopButton(
                        active = loop != null,
                        picking = pickingLoop,
                        enabled = prepared,
                        onClick = onLoop,
                    )
                }
                FilledIconButton(
                    onClick = onToggle,
                    enabled = prepared,
                    modifier = Modifier.size(56.dp),
                ) {
                    if (playing) {
                        PauseGlyph()
                    } else {
                        Icon(
                            Icons.Filled.PlayArrow,
                            contentDescription = stringResource(R.string.cd_play),
                            modifier = Modifier.size(30.dp),
                        )
                    }
                }
                Row(
                    Modifier.weight(1f),
                    horizontalArrangement = Arrangement.End,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    SpeedButton(
                        speed = speed,
                        enabled = prepared,
                        onPick = onSpeed,
                        onCustom = { customSpeedOpen = true },
                    )
                    Spacer(Modifier.width(6.dp))
                    Text(
                        formatTime(duration.toDouble()),
                        style = MaterialTheme.typography.labelMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        maxLines = 1,
                    )
                }
            }
            if (errorText != null) {
                PlayerNote(errorText, MaterialTheme.colorScheme.error)
            }
            if (transposeUnsupported) {
                PlayerNote(stringResource(R.string.pitch_unsupported))
            }
            if (speedUnsupported) {
                PlayerNote(stringResource(R.string.speed_unsupported))
            }
        }
    }

    if (customSpeedOpen) {
        CustomSpeedDialog(
            initial = speed,
            onDismiss = { customSpeedOpen = false },
            onApply = { picked ->
                customSpeedOpen = false
                onSpeed(picked)
            },
        )
    }
}

@Composable
private fun PlayerNote(text: String, color: Color = MaterialTheme.colorScheme.onSurfaceVariant) {
    Text(
        text,
        style = MaterialTheme.typography.bodySmall,
        color = color,
        modifier = Modifier.padding(start = 16.dp, end = 16.dp, bottom = 8.dp),
    )
}

/**
 * The loop switch: off, picking, or armed.
 *
 * It is a box rather than an `IconButton` because the tinted container is what
 * says "a loop is set"; the glyph alone is too small to carry that.
 */
@Composable
private fun LoopButton(
    active: Boolean,
    picking: Boolean,
    enabled: Boolean,
    onClick: () -> Unit,
) {
    val container = when {
        picking -> MaterialTheme.colorScheme.secondaryContainer
        active -> MaterialTheme.colorScheme.primaryContainer
        else -> Color.Transparent
    }
    val tint = when {
        picking || active -> MaterialTheme.colorScheme.onSurface
        else -> MaterialTheme.colorScheme.onSurfaceVariant
    }
    val label = when {
        picking -> stringResource(R.string.cd_loop_cancel)
        active -> stringResource(R.string.cd_loop_clear)
        else -> stringResource(R.string.cd_loop_start)
    }
    Box(
        Modifier
            .size(52.dp)
            .clip(CircleShape)
            .background(container)
            .clickable(enabled = enabled, onClickLabel = label, onClick = onClick)
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        LoopGlyph(
            color = tint.copy(alpha = if (enabled) 1f else 0.38f),
            modifier = Modifier.size(24.dp),
        )
    }
}

/**
 * The speed as a menu: the presets this file lists, plus a custom one.
 *
 * A dropdown rather than the cycling button 1.1.4 shipped: a cycle has to be
 * tapped through to reach a value, and it never shows what else is on offer.
 * The glyph is a chevron, so the control says "there is more here" before it is
 * touched.
 */
@Composable
private fun SpeedButton(
    speed: Float,
    enabled: Boolean,
    onPick: (Float) -> Unit,
    onCustom: () -> Unit,
) {
    var open by remember { mutableStateOf(false) }
    val label = stringResource(R.string.cd_speed)
    val normal = speed == 1f
    Box {
        Row(
            Modifier
                .height(52.dp)
                .widthIn(min = 64.dp)
                .clip(RoundedCornerShape(16.dp))
                .clickable(enabled = enabled, onClickLabel = label) { open = true }
                .semantics { contentDescription = label }
                .padding(horizontal = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                stringResource(R.string.speed_multiplier, formatSpeed(speed)),
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.SemiBold,
                color = if (normal) {
                    MaterialTheme.colorScheme.onSurfaceVariant
                } else {
                    MaterialTheme.colorScheme.primary
                },
            )
            Icon(
                Icons.Filled.ArrowDropDown,
                contentDescription = null,
                modifier = Modifier.size(20.dp),
                tint = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        DropdownMenu(expanded = open && enabled, onDismissRequest = { open = false }) {
            PlaybackParams.SPEEDS.forEach { option ->
                DropdownMenuItem(
                    text = {
                        Text(stringResource(R.string.speed_multiplier, formatSpeed(option)))
                    },
                    onClick = {
                        open = false
                        onPick(option)
                    },
                    trailingIcon = if (option == speed) {
                        { Icon(Icons.Filled.Check, contentDescription = null) }
                    } else {
                        null
                    },
                )
            }
            HorizontalDivider()
            DropdownMenuItem(
                text = { Text(stringResource(R.string.speed_custom)) },
                onClick = {
                    open = false
                    onCustom()
                },
            )
        }
    }
}

/**
 * The custom speed, a slider over the whole range the player accepts.
 *
 * The number is printed above the slider because a slider alone gives no
 * reading: the label follows the finger as it moves, so the value is known
 * before it is applied.
 */
@Composable
private fun CustomSpeedDialog(
    initial: Float,
    onDismiss: () -> Unit,
    onApply: (Float) -> Unit,
) {
    var draft by remember { mutableFloatStateOf(PlaybackParams.customSpeed(initial)) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(stringResource(R.string.speed_custom_title)) },
        text = {
            Column {
                Text(
                    stringResource(R.string.speed_multiplier, formatSpeed(draft)),
                    style = MaterialTheme.typography.headlineMedium,
                    fontWeight = FontWeight.Bold,
                    color = MaterialTheme.colorScheme.primary,
                )
                Spacer(Modifier.height(2.dp))
                Text(
                    stringResource(R.string.speed_custom_hint),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Spacer(Modifier.height(12.dp))
                Slider(
                    value = draft,
                    onValueChange = { draft = PlaybackParams.customSpeed(it) },
                    valueRange = PlaybackParams.MIN_SPEED..PlaybackParams.MAX_SPEED,
                    steps = PlaybackParams.SPEED_STEPS,
                    modifier = Modifier.fillMaxWidth(),
                )
                Row(
                    Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(
                        stringResource(
                            R.string.speed_multiplier,
                            formatSpeed(PlaybackParams.MIN_SPEED),
                        ),
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    Text(
                        stringResource(
                            R.string.speed_multiplier,
                            formatSpeed(PlaybackParams.MAX_SPEED),
                        ),
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
        },
        confirmButton = {
            TextButton(onClick = { onApply(draft) }) {
                Text(stringResource(R.string.action_apply))
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text(stringResource(R.string.action_cancel))
            }
        },
    )
}

/**
 * The repeat glyph, drawn because only `material-icons-core` is on the
 * classpath and it has no `Repeat`.
 *
 * The two polygons are Material's own repeat path at 24 dp, filled and scaled.
 */
@Composable
private fun LoopGlyph(color: Color, modifier: Modifier = Modifier) {
    Canvas(modifier) {
        val unit = size.width / 24f
        fun polygon(points: List<Offset>): Path = Path().apply {
            moveTo(points.first().x * unit, points.first().y * unit)
            for (point in points.drop(1)) lineTo(point.x * unit, point.y * unit)
            close()
        }
        drawPath(
            polygon(
                listOf(
                    Offset(7f, 7f), Offset(17f, 7f), Offset(17f, 10f), Offset(21f, 6f),
                    Offset(17f, 2f), Offset(17f, 5f), Offset(5f, 5f), Offset(5f, 11f),
                    Offset(7f, 11f),
                ),
            ),
            color,
        )
        drawPath(
            polygon(
                listOf(
                    Offset(17f, 17f), Offset(7f, 17f), Offset(7f, 14f), Offset(3f, 18f),
                    Offset(7f, 22f), Offset(7f, 19f), Offset(19f, 19f), Offset(19f, 13f),
                    Offset(17f, 13f),
                ),
            ),
            color,
        )
    }
}

@Composable
private fun PauseGlyph(size: Dp = 30.dp) {
    val color = LocalContentColor.current
    val label = stringResource(R.string.cd_pause)
    Canvas(
        Modifier
            .size(size)
            .semantics { contentDescription = label },
    ) {
        // Material's pause path on a 24 dp viewport: two 4 dp bars, a 4 dp gap,
        // 14 dp tall. Both are scaled and centred here, because the bars used to
        // be drawn from x = 0 and read as if the whole glyph had slipped left.
        val barWidth = this.size.width * 4f / 24f
        val gap = this.size.width * 4f / 24f
        val barHeight = this.size.height * 14f / 24f
        val left = (this.size.width - (barWidth * 2f + gap)) / 2f
        val top = (this.size.height - barHeight) / 2f
        val corner = CornerRadius(barWidth / 4f, barWidth / 4f)
        drawRoundRect(
            color = color,
            topLeft = Offset(left, top),
            size = Size(barWidth, barHeight),
            cornerRadius = corner,
        )
        drawRoundRect(
            color = color,
            topLeft = Offset(left + barWidth + gap, top),
            size = Size(barWidth, barHeight),
            cornerRadius = corner,
        )
    }
}

@Composable
private fun AnalysisProgressView(progress: AnalysisProgress) {
    Column(
        Modifier
            .fillMaxSize()
            .padding(32.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Text(
            stringResource(R.string.analyzing_title),
            style = MaterialTheme.typography.titleMedium,
        )
        Spacer(Modifier.height(20.dp))
        Text(
            stringResource(R.string.analyzing_percent, progress.percent),
            style = MaterialTheme.typography.displaySmall,
            fontWeight = FontWeight.Bold,
        )
        Spacer(Modifier.height(16.dp))
        LinearProgressIndicator(
            progress = { progress.percent / 100f },
            modifier = Modifier
                .fillMaxWidth()
                .height(10.dp)
                .clip(RoundedCornerShape(5.dp)),
        )
        Spacer(Modifier.height(12.dp))
        Text(
            stringResource(progress.stage.labelRes),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Spacer(Modifier.height(18.dp))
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
