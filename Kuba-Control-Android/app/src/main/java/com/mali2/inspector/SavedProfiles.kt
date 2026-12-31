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

    /** Profile slot chosen for each kind of sound. */
    fun rules(context: Context): Map<AutoProfile.Kind, Int> {
        val saved = studio(context)?.optJSONObject("auto") ?: return emptyMap()
        return AutoProfile.Kind.entries.mapNotNull { kind ->
            val slot = saved.optInt(kind.name.lowercase(), -1)
            if (slot in 0..3) kind to slot else null
        }.toMap()
    }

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
        if (curve == null) editor.remove("curve") else editor.putString("curve", MusicEq.json(curve).toString())
        editor.apply()
    }
}
