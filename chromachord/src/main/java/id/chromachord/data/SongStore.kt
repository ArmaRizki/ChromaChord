package id.chromachord.data

import android.content.ContentValues
import android.content.Context
import android.database.Cursor
import android.database.sqlite.SQLiteDatabase
import android.database.sqlite.SQLiteOpenHelper

/** One analysed (or still unanalysed) song in the library. */
data class Song(
    val id: Long,
    val title: String,
    /** The persisted SAF URI. The audio itself is never copied. */
    val uri: String,
    val durationSec: Double,
    /** Ready-made subtitle, e.g. `4/4 · 120 BPM · C · G · Am · F`. */
    val preview: String?,
    /** Cached schema-v2 report, or null until the song is analysed. */
    val reportJson: String?,
    val analyzedAt: Long,
) {
    val analyzed: Boolean get() = reportJson != null
}

/**
 * The song library: a URI, a title and the cached analysis.
 *
 * Only the report is stored; the audio stays wherever the user picked it, and
 * the persisted SAF permission keeps the URI readable after a reboot.
 */
class SongStore(context: Context) :
    SQLiteOpenHelper(context.applicationContext, "ChromaChord.db", null, 1) {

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
                analyzed_at INTEGER NOT NULL DEFAULT 0
            )
            """.trimIndent(),
        )
    }

    override fun onUpgrade(db: SQLiteDatabase, oldVersion: Int, newVersion: Int) {
        // Version 1 is the first schema; later versions migrate here.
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
     * "Belum dianalisis · 8:00" instead of "Siap dianalisis", which would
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
        }
        writableDatabase.update("songs", values, "id = ?", arrayOf(id.toString()))
    }

    private fun Cursor.toSong(): Song = Song(
        id = getLong(getColumnIndexOrThrow("id")),
        title = getString(getColumnIndexOrThrow("title")),
        uri = getString(getColumnIndexOrThrow("uri")),
        durationSec = getDouble(getColumnIndexOrThrow("duration_sec")),
        preview = getString(getColumnIndexOrThrow("preview")),
        reportJson = getString(getColumnIndexOrThrow("report_json")),
        analyzedAt = getLong(getColumnIndexOrThrow("analyzed_at")),
    )
}
