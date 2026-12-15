package com.mali2.inspector

import org.junit.Assert.*
import org.junit.Test

class AmbientTest {
    @Test fun noiseAndQuietNeedSustainedSignal() {
        val a = Ambient()
        repeat(3) { assertNull(a.tick(-20.0)) }
        assertEquals(AncIdentity.Mode.ANC, a.tick(-20.0))
        repeat(9) { assertNull(a.tick(-60.0)) }
        assertEquals(AncIdentity.Mode.NORMAL, a.tick(-60.0))
    }
    @Test fun rejectDropoutsPeaksAndTransientNoise() {
        val a = Ambient()
        repeat(15) {
            assertNull(a.tick(-100.0))
            assertNull(a.tick(-1.0))
            assertNull(a.tick(-30.0))
            assertNull(a.tick(-44.0))
        }
    }
}
