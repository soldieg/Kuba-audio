package com.mali2.inspector

import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.max
import kotlin.math.sqrt

/** Pure math for the music EQ. The number of gains selects the band layout. */
object MusicEq {
    private const val LIMIT = 12.0

    private val layouts: Map<Int, List<Double>> = listOf(
        List(10) { 31.25 * (1 shl it) },
        listOf(25, 40, 63, 100, 160, 250, 400, 630, 1000, 1600, 2500, 4000, 6300, 10000, 16000).map { it.toDouble() },
        listOf(
            20.0, 25.0, 31.5, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0, 315.0, 400.0, 500.0, 630.0,
            800.0, 1000.0, 1250.0, 1600.0, 2000.0, 2500.0, 3150.0, 4000.0, 5000.0, 6300.0, 8000.0, 10000.0,
            12500.0, 16000.0, 20000.0
        )
    ).associateBy { it.size }

    val sizes get() = layouts.keys

    /** A gain list for each ear plus the balance in dB. Positive balance favours the right ear. */
    data class Curve(val left: List<Double>, val right: List<Double>, val balance: Double = 0.0) {
        val size get() = left.size
        fun ear(channel: Int) = if (channel == 0) left else right
    }

    fun centres(size: Int): List<Double> = layouts.getValue(size)

    /** Upper edge of each band: the geometric mean between neighbouring centres. */
    fun cutoffs(size: Int): List<Float> = centres(size).let { hz ->
        List(size) { if (it == size - 1) 22_000f else sqrt(hz[it] * hz[it + 1]).toFloat() }
    }

    fun valid(curve: Curve) = curve.size in layouts && curve.right.size == curve.size &&
        (curve.left + curve.right + curve.balance).all { it.isFinite() && it in -LIMIT..LIMIT }

    /** Lowers both ears by the largest boost to avoid clipping, then lowers one ear for balance. */
    fun inputGain(curve: Curve, channel: Int): Float {
        val headroom = max(0.0, (curve.left + curve.right).max())
        val balance = if (channel == 0) max(0.0, curve.balance) else max(0.0, -curve.balance)
        return (-headroom - balance).toFloat()
    }

    /** Returns null unless [json] holds a complete curve inside the limits. */
    fun parse(json: JSONObject?): Curve? {
        fun gains(name: String): List<Double>? =
            json?.optJSONArray(name)?.let { values -> List(values.length()) { values.optDouble(it) } }
        return Curve(gains("l") ?: return null, gains("r") ?: return null, json?.optDouble("bal", 0.0) ?: 0.0)
            .takeIf(::valid)
    }

    fun json(curve: Curve): JSONObject = JSONObject()
        .put("l", JSONArray(curve.left)).put("r", JSONArray(curve.right)).put("bal", curve.balance)
}
