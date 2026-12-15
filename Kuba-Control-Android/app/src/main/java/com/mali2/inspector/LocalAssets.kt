package com.mali2.inspector

internal object LocalAssets {
    private val asset = Regex(
        """file:///android_asset/(?:pt[.]js|en[.]js|audio-ui[.]js|cuba_v4/(?:index[.]html|controls[.]js|studio[.]js|assets/[a-zA-Z0-9_-]+[.]png))"""
    )

    fun permits(url: String) = asset.matches(url)
}
