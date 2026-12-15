package com.mali2.inspector

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class LocalAssetsTest {
    @Test fun allowsBundledControls() {
        for (path in listOf("cuba_v4/index.html", "pt.js", "en.js", "audio-ui.js", "cuba_v4/controls.js", "cuba_v4/studio.js", "cuba_v4/assets/mali2-closed.png")) {
            assertTrue(path, LocalAssets.permits("file:///android_asset/$path"))
        }
    }

    @Test fun rejectsForeignResources() {
        for (url in listOf("https://example.org/pt.js", "content://provider/file", "file:///sdcard/en.js",
            "file:///android_asset/cuba_v4/assets/../en.js", "file:///android_asset/cuba_v4/assets/x.js",
            "file:///android_asset/cuba_v4/assets/%2e%2e/en.js", "file:///android_asset/unknown.js")) {
            assertFalse(url, LocalAssets.permits(url))
        }
    }
}
