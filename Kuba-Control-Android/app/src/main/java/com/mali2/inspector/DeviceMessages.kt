package com.mali2.inspector

import android.content.Context
import com.mali2.inspector.AncIdentity.Fault

internal object DeviceMessages {
    @JvmStatic
    fun describe(context: Context, error: Throwable): String {
        if (error !is AncIdentity.Failure) {
            return error.localizedMessage ?: context.getString(R.string.unavailable)
        }
        val message = when (error.fault) {
            Fault.VERSION_FORMAT -> R.string.anc_version_format
            Fault.FAMILY_FORMAT -> R.string.anc_family_format
            Fault.UNSUPPORTED_CHIP -> R.string.anc_unsupported_chip
            Fault.MODE_REJECTED -> R.string.anc_mode_rejected
            Fault.GAIN_FORMAT -> R.string.anc_gain_format
            Fault.GAIN_VALUE -> R.string.anc_gain_value
            Fault.GAIN_RANGE -> R.string.anc_gain_range
            Fault.GAIN_PAIR -> R.string.anc_gain_pair
            Fault.INCOMPLETE_PROFILE -> R.string.anc_incomplete_profile
            Fault.PROFILE_RANGE -> R.string.anc_profile_range
            Fault.INTERRUPTED -> R.string.anc_interrupted
            Fault.FILTER_SIZE -> R.string.anc_filter_size
            Fault.HEADER -> R.string.anc_header
            Fault.LENGTH -> R.string.anc_length
            Fault.CHECKSUM -> R.string.anc_checksum
            Fault.UNEXPECTED -> R.string.anc_unexpected
            Fault.UNSUPPORTED_VERSION -> R.string.anc_unsupported_version
            Fault.GAIN_MISMATCH -> R.string.anc_gain_mismatch
            Fault.REJECTED -> R.string.anc_rejected
            Fault.RECOVERED -> R.string.anc_recovered
            Fault.PARTIAL -> R.string.anc_partial
        }
        val value = when (val detail = error.detail) {
            is AncIdentity.Gain -> context.resources.getStringArray(R.array.gain_names)[detail.ordinal]
            is Throwable -> describe(context, detail)
            else -> detail
        }
        return if (value == null) context.getString(message) else context.getString(message, value)
    }
}
