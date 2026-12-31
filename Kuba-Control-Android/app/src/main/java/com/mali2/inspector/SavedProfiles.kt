package com.mali2.inspector

import android.content.Context
import android.content.SharedPreferences
import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject

/** What the user pinned or saved, readable without the screen open. */
internal object SavedProfiles {
    class Profile(
        val mode: AncIdentity.Mode?,
        val anc: DoubleArray?,
        val trans: DoubleArray?,
        val curve: MusicEq.Curve?
    )

    class Pinned(val mode: AncIdentity.Mode?, val gains: IntArray?)

    fun prefs(context: Context): SharedPreferences =
        context.getSharedPreferences("cuba_eq_layout", Context.MODE_PRIVATE)

    fun mode(name: String?) = AncIdentity.Mode.entries.firstOrNull { it.name.equals(name, ignoreCase = true) }

    private fun studio(context: Context): JSONObject? = try {
        prefs(context).getString("studio-v1", null)?.let(::JSONObject)
    } catch (damaged: JSONException) {
        null
    }

    private fun pair(json: JSONObject?, name: String): DoubleArray? = json?.optJSONArray(name)
        ?.takeIf { it.length() == 2 }
        ?.let { values -> DoubleArray(2) { values.optDouble(it) } }
        ?.takeIf { pair -> pair.all { it.isFinite() } }

    fun parse(json: JSONObject?): Profile? {
        if (json == null) return null
        val gains = json.optJSONObject("gains")
        return Profile(
            mode(json.optString("mode")), pair(gains, "anc"), pair(gains, "trans"),
            MusicEq.parse(json.optJSONObject("eq"))
        )
    }

    fun room(context: Context, index: Int): Profile? =
        parse(studio(context)?.optJSONArray("rooms")?.optJSONObject(index))

    fun rules(context: Context): List<AutoProfile.Rule> {
        val saved = studio(context)?.optJSONArray("rules") ?: return emptyList()
        return List(saved.length()) { saved.optJSONObject(it) }.filterNotNull().mapNotNull { json ->
            val kind = AutoProfile.Kind.entries.firstOrNull { it.name.equals(json.optString("kind"), true) }
            val app = json.optString("app").ifEmpty { null }
            val room = json.optInt("room", -1).takeIf { it in 0..3 }
            val curve = MusicEq.parse(json.optJSONObject("curve"))
            if ((kind == null && app == null) || (room == null && curve == null)) null
            else AutoProfile.Rule(kind, app, room, curve)
        }
    }

    /** What the notification panel shows. Both options are changed in the app. */
    fun panel(context: Context) = prefs(context).getBoolean("panel", true)
    fun hideIcon(context: Context) = prefs(context).getBoolean("panelHideIcon", false)

    fun cycle(context: Context): List<AncIdentity.Mode> {
        val saved = studio(context)?.optJSONArray("cycle")
        val modes = if (saved == null) emptyList() else List(saved.length()) { mode(saved.optString(it)) }
        return modes.filterNotNull().distinct().takeIf { it.size >= 2 } ?: AutoProfile.defaultCycle
    }

    fun pinned(context: Context, address: String): Pinned? {
        val saved = prefs(context)
        if (!saved.getBoolean("remember", false) || saved.getString("deviceCache", null) != address) return null
        val gains = try {
            saved.getString("gainCache", null)?.let(::JSONArray)?.takeIf { it.length() == 4 }
                ?.let { values -> IntArray(4) { values.getInt(it) } }
        } catch (damaged: JSONException) {
            null
        }
        val mode = mode(saved.getString("modeCache", null))
        return if (gains == null && mode == null) null else Pinned(mode, gains)
    }

    /** Keeps mode and gains for the next connections. */
    fun pin(context: Context, address: String, mode: AncIdentity.Mode?, gains: IntArray) {
        val editor = prefs(context).edit().putBoolean("remember", true).putString("deviceCache", address)
            .putString("gainCache", JSONArray(gains.toList()).toString())
        if (mode == null) editor.remove("modeCache") else editor.putString("modeCache", mode.name)
        editor.apply()
    }

    fun rememberMode(context: Context, address: String, mode: AncIdentity.Mode) {
        val saved = prefs(context)
        if (saved.getBoolean("remember", false) && saved.getString("deviceCache", null) == address) {
            saved.edit().putString("modeCache", mode.name).apply()
        }
    }

    private fun eq(context: Context) = context.getSharedPreferences("music_eq", Context.MODE_PRIVATE)

    fun curve(context: Context): MusicEq.Curve? = try {
        eq(context).getString("curve", null)?.let { MusicEq.parse(JSONObject(it)) }
    } catch (damaged: JSONException) {
        null
    }

    fun saveCurve(context: Context, curve: MusicEq.Curve?) {
        val editor = eq(context).edit()
        if (curve == null) editor.remove("curve")
        else MusicEq.json(curve).toString().let { editor.putString("curve", it).putString("last", it) }
        editor.apply()
    }

    /** The curve to use when EQ is turned on away from the app. */
    fun lastCurve(context: Context): MusicEq.Curve = try {
        eq(context).getString("last", null)?.let { MusicEq.parse(JSONObject(it)) }
    } catch (damaged: JSONException) {
        null
    } ?: MusicEq.Curve(List(10) { 0.0 }, List(10) { 0.0 })
}
