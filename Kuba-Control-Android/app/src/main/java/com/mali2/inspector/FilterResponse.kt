package com.mali2.inspector

import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.*

internal object FilterResponse {
    private val header = byteArrayOf(1,0,2,0,0,0,0,0,24,1,3,0,24,1,-56,0)
    fun decode(raw: ByteArray): List<List<Double>> {
        fun checkData(ok: Boolean) {
            if (!ok) throw AncIdentity.Failure(AncIdentity.Fault.FILTER_SIZE)
        }
        checkData(raw.size == 496 && raw.copyOf(16).contentEquals(header))
        val data = ByteBuffer.wrap(raw).order(ByteOrder.LITTLE_ENDIAN)
        data.position(16)
        return listOf(7,5).map { count ->
            val sections = List(count) {
                val k = DoubleArray(5) { data.double }
                checkData(k.all(Double::isFinite) && abs(k[4]) < 1 && abs(k[3]) < 1+k[4])
                k
            }
            List(501) { sample ->
                val a = 2*PI*1e-6*500000.0.pow(sample/500.0)
                val c1=cos(a); val c2=cos(2*a)
                val s1=sin(a); val s2=sin(2*a)
                fun power(b: Double,c: Double,d: Double): Double =
                    (b+c*c1+d*c2).pow(2)+(c*s1+d*s2).pow(2)
                sections.sumOf { k ->
                    val v=10*log10(power(k[0],k[1],k[2])/power(1.0,k[3],k[4]))
                    checkData(v.isFinite() && abs(v)<200)
                    v
                }
            }
        }
    }
}
