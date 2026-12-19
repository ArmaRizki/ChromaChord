package id.chromachord.data

import android.content.ContentValues
import android.content.Context
import android.database.Cursor
import android.database.sqlite.SQLiteDatabase
import android.database.sqlite.SQLiteOpenHelper
import id.chromachord.analysis.Report

/** One analysed (or still unanalysed) song in the library. */
data class Song(
    val id: Long,
    val title: String,
    /** The persisted SAF URI. The audio itself is never copied. */
    val uri: String,
    val durationSec: Double,
    /** Ready-made subtitle, e.g. `150 chords · C · G · Am · F`. */
    val preview: String?,
    /** Cached schema-v3 report, or null until the song is analysed. */
    val reportJson: String?,
    val analyzedAt: Long,
    /** Where playback last stopped, in milliseconds. 0 means the beginning. */
    val lastPosMs: Long = 0,
) {
    val analyzed: Boolean get() = reportJson != null
}

/**
 * What the Settings screen needs to describe the data row: how many songs
 * are in the library (clearing removes every one of them), how many of those
 * have a cached report, and roughly how big those reports are.
 */
data class AnalysisCacheStats(
    val libraryCount: Int,
    val cachedCount: Int,
    val bytes: Long,
)

/**
 * The song library: a URI, a title and the cached analysis.
 *
 * Only the report is stored; the audio stays wherever the user picked it, and
 * the persisted SAF permission keeps the URI readable after a reboot.
 */
class SongStore(context: Context) :
    SQLiteOpenHelper(context.applicationContext, "ChromaChord.db", null, 5) {

    override fun onCreate(db: SQLiteDatabase) {
        db.execSQL(
            """
            CREATE TABLE songs(
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL,
                uri TEXT NOT NULL UNIQUE,
                duration_sec REAL NOT NULL DEFAULT 0,
                preview TEXT,
                report_json TEXT,
                analyzed_at INTEGER NOT NULL DEFAULT 0,
                last_pos_ms INTEGER NOT NULL DEFAULT 0
            )
            """.trimIndent(),
        )
    }

    override fun onUpgrade(db: SQLiteDatabase, oldVersion: Int, newVersion: Int) {
        // Version 1 is the first schema; later versions migrate here.
        if (oldVersion < 3) dropFlattenedElevenths(db)
        if (oldVersion < 4) {
            db.execSQL("ALTER TABLE songs ADD COLUMN last_pos_ms INTEGER NOT NULL DEFAULT 0")
        }
        if (oldVersion < 5) refreshPreviews(db)
    }

    /**
     * Forget cached reports that collapsed `11` and `13` into `7/9` and `7/13`.
     *
     * Engine 1.1.2 gives both dictionary qualities their own type, but a report
     * cached before it kept the flattened labels forever, because nothing
     * re-analyses on open. Only those rows are cleared: their raw label ends in
     * `:11` or `:13`, so anything else stays analysed and free.
     */
    private fun dropFlattenedElevenths(db: SQLiteDatabase) {
        db.execSQL(
            """
            UPDATE songs
               SET report_json = NULL, preview = NULL, analyzed_at = 0
             WHERE report_json LIKE '%:11"%' OR report_json LIKE '%:13"%'
            """.trimIndent(),
        )
    }

    /**
     * Rebuild the library subtitle from the cached report.
     *
     * v2 of the analysis dropped the bar grid, so a stored subtitle still read
     * "4/4 · 120 BPM · 150 bars" for a chart that no longer has bars. v5 of the
     * app switched previews from Indonesian to English ("150 chords · ...").
     * The segments are unchanged, so the text is rebuilt from the cache rather
     * than forcing the user to re-analyse every song.
     *
     * The database handle passed to `onUpgrade` is used directly: `writableDatabase`
     * would re-enter the helper while it is opening.
     */
    private fun refreshPreviews(db: SQLiteDatabase) {
        val updates = mutableListOf<Pair<Long, String>>()
        db.query(
            "songs",
            arrayOf("id", "report_json"),
            "report_json IS NOT NULL",
            null,
            null,
            null,
            null,
        ).use { cursor ->
            while (cursor.moveToNext()) {
                val id = cursor.getLong(0)
                val json = cursor.getString(1) ?: continue
                // A corrupt row keeps its old subtitle; the next open of the
                // song reports the cache as corrupt and offers a re-analysis.
                val preview = runCatching { Report.parse(json).preview() }.getOrNull() ?: continue
                updates += id to preview
            }
        }
        for ((id, preview) in updates) {
            val values = ContentValues().apply { put("preview", preview) }
            db.update("songs", values, "id = ?", arrayOf(id.toString()))
        }
    }

    fun list(): List<Song> =
        readableDatabase
            .query("songs", null, null, null, null, null, "analyzed_at DESC, id DESC")
            .use { cursor ->
                buildList {
                    while (cursor.moveToNext()) add(cursor.toSong())
                }
            }

    fun get(id: Long): Song? =
        readableDatabase
            .query("songs", null, "id = ?", arrayOf(id.toString()), null, null, null)
            .use { cursor -> if (cursor.moveToFirst()) cursor.toSong() else null }

    /** Insert the picked file, or return the row that already points at it. */
    fun insertOrGet(title: String, uri: String): Long {
        readableDatabase
            .query("songs", arrayOf("id"), "uri = ?", arrayOf(uri), null, null, null)
            .use { cursor ->
                if (cursor.moveToFirst()) return cursor.getLong(0)
            }
        val values = ContentValues().apply {
            put("title", title)
            put("uri", uri)
        }
        return writableDatabase.insertOrThrow("songs", null, values)
    }

    fun saveAnalysis(id: Long, durationSec: Double, preview: String, reportJson: String) {
        val values = ContentValues().apply {
            put("duration_sec", durationSec)
            put("preview", preview)
            put("report_json", reportJson)
            put("analyzed_at", System.currentTimeMillis())
            // A fresh analysis has new chord boundaries, so a position saved
            // against the old ones is no longer where the user was.
            put("last_pos_ms", 0)
        }
        writableDatabase.update("songs", values, "id = ?", arrayOf(id.toString()))
    }

    /**
     * Replace a cached report after a hand edit.
     *
     * Unlike [saveAnalysis] this leaves `analyzed_at` alone: editing a chord is
     * not a new analysis, and the library would otherwise reshuffle every time
     * a chord is corrected. The preview is rebuilt because an edited chord may
     * be one of the four the library row names.
     */
    fun saveEditedReport(id: Long, preview: String, reportJson: String) {
        val values = ContentValues().apply {
            put("preview", preview)
            put("report_json", reportJson)
        }
        writableDatabase.update("songs", values, "id = ?", arrayOf(id.toString()))
    }

    fun delete(id: Long) {
        writableDatabase.delete("songs", "id = ?", arrayOf(id.toString()))
    }

    /**
     * Record a length without an analysis.
     *
     * Used when a file is refused for being too long: the row then reads
     * "Not analyzed · 8:00" instead of "Ready to analyze", which would
     * promise something the device will never deliver.
     */
    fun setDuration(id: Long, durationSec: Double) {
        val values = ContentValues().apply { put("duration_sec", durationSec) }
        writableDatabase.update("songs", values, "id = ?", arrayOf(id.toString()))
    }

    /** Drop the cached report so the next open analyses the audio again. */
    fun clearAnalysis(id: Long) {
        val values = ContentValues().apply {
            putNull("report_json")
            putNull("preview")
            put("analyzed_at", 0)
            put("last_pos_ms", 0)
        }
        writableDatabase.update("songs", values, "id = ?", arrayOf(id.toString()))
    }

    /** Save where playback stopped, in milliseconds. */
    fun setLastPosition(id: Long, positionMs: Long) {
        val values = ContentValues().apply { put("last_pos_ms", positionMs.coerceAtLeast(0L)) }
        writableDatabase.update("songs", values, "id = ?", arrayOf(id.toString()))
    }

    /**
     * How many songs are in the library, how many have a cached report, and
     * roughly how big all of those reports are.
     */
    fun analysisCacheStats(): AnalysisCacheStats =
        readableDatabase.rawQuery(
            """
            SELECT COUNT(*),
                   SUM(CASE WHEN report_json IS NOT NULL THEN 1 ELSE 0 END),
                   COALESCE(SUM(CASE WHEN report_json IS NOT NULL
                                     THEN LENGTH(CAST(report_json AS BLOB)) END), 0)
              FROM songs
            """.trimIndent(),
            null,
        ).use { cursor ->
            if (cursor.moveToFirst()) {
                AnalysisCacheStats(cursor.getInt(0), cursor.getInt(1), cursor.getLong(2))
            } else {
                AnalysisCacheStats(0, 0, 0)
            }
        }

    /**
     * Remove every song from the library, along with its cached analysis and
     * saved position. The audio files on the device are not touched.
     */
    fun clearLibrary() {
        writableDatabase.delete("songs", null, null)
    }

    /** Forget every saved playback position without touching the reports. */
    fun clearAllPositions() {
        val values = ContentValues().apply { put("last_pos_ms", 0) }
        writableDatabase.update("songs", values, "last_pos_ms != 0", null)
    }

    private fun Cursor.toSong(): Song = Song(
        id = getLong(getColumnIndexOrThrow("id")),
        title = getString(getColumnIndexOrThrow("title")),
        uri = getString(getColumnIndexOrThrow("uri")),
        durationSec = getDouble(getColumnIndexOrThrow("duration_sec")),
        preview = getString(getColumnIndexOrThrow("preview")),
        reportJson = getString(getColumnIndexOrThrow("report_json")),
        analyzedAt = getLong(getColumnIndexOrThrow("analyzed_at")),
        lastPosMs = getLong(getColumnIndexOrThrow("last_pos_ms")),
    )
}
