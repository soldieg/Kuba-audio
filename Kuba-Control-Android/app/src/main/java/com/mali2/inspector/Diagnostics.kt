package com.mali2.inspector

import java.io.IOException
import java.security.MessageDigest

/** Complete check of one unit. It compares every reading with the unit used to build the app. */
internal object Diagnostics {
    enum class Result { OK, DIFFERENT, FAILED, INFO }

    class Line(val result: Result, val name: String, val note: String)

    private val fixedReplies = mapOf(
        0x2E to ("ANC structure" to "01"),
        0x30 to ("Filter block size" to "F0010000"),
        0x39 to ("Chip" to "07"),
        0x3E to ("ANC channel" to "01"),
        0x43 to ("Filter limit" to "0A")
    )
    private const val FILTER_HASH = "3033b93cb5114f51"

    private fun hex(bytes: ByteArray) = bytes.joinToString("") { "%02X".format(it) }

    private fun check(name: String, action: () -> Line): Line = try {
        action()
    } catch (error: IOException) {
        val detail = if (error is AncIdentity.Failure) error.fault.name + (error.detail as? String).orEmpty() else "no reply"
        Line(Result.FAILED, name, detail)
    }

    /** [mode] is the mode in use. Without it the mode test is skipped, because it could not be put back. */
    fun earbuds(session: AncIdentity.Session, mode: AncIdentity.Mode?): List<Line> {
        val lines = mutableListOf(Line(Result.OK, "ANC protocol", session.identity.protocol))
        lines += check("Reply time") {
            val start = System.nanoTime()
            repeat(5) { session.probe(0x04) }
            Line(Result.INFO, "Reply time", "${(System.nanoTime() - start) / 5_000_000} ms")
        }
        for ((command, expected) in fixedReplies) {
            val (name, value) = expected
            lines += check(name) {
                val reply = hex(session.probe(command))
                Line(if (reply == value) Result.OK else Result.DIFFERENT, name, "0x%02X = %s".format(command, reply))
            }
        }
        lines += check("All gains block") {
            val size = session.probe(0x2C).size
            Line(if (size in 235..236) Result.OK else Result.DIFFERENT, "All gains block", "$size bytes")
        }
        for (gain in AncIdentity.Gain.entries) {
            lines += check(gain.name) {
                Line(Result.OK, gain.name, "%.5f dB".format(java.util.Locale.ROOT, AncIdentity.db(session.readGain(gain))))
            }
        }
        lines += check("Gain write") {
            session.checkGainWrite()
            Line(Result.OK, "Gain write", "same value confirmed")
        }
        lines += check("ANC filters") {
            val file = session.readFilterFile()
            val hash = hex(MessageDigest.getInstance("SHA-256").digest(file)).take(16).lowercase()
            FilterResponse.decode(file)
            Line(if (hash == FILTER_HASH) Result.OK else Result.DIFFERENT, "ANC filters", hash)
        }
        if (mode == null) lines += Line(Result.INFO, "Modes", "skipped: choose a mode in the app first")
        else lines += check("Modes") {
            try {
                AncIdentity.Mode.entries.forEach(session::setMode)
            } finally {
                session.setMode(mode)
            }
            Line(Result.OK, "Modes", "3 confirmed")
        }
        return lines
    }

    fun text(lines: List<Line>) = lines.joinToString("\n") {
        val mark = when (it.result) {
            Result.OK -> "[ok]"
            Result.DIFFERENT -> "[≠]"
            Result.FAILED -> "[x]"
            Result.INFO -> "[i]"
        }
        "$mark ${it.name}: ${it.note}"
    }
}
