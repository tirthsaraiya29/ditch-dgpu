package com.ditchdgpu.mobile.data

import android.content.Context

class HostStore(context: Context) {
    private val prefs = context.getSharedPreferences("ditch_host", Context.MODE_PRIVATE)

    var hostUrl: String
        get() = prefs.getString("host_url", "") ?: ""
        set(value) = prefs.edit().putString("host_url", value.trim().trimEnd('/')).apply()

    var token: String
        get() = prefs.getString("bearer_token", "") ?: ""
        set(value) = prefs.edit().putString("bearer_token", value).apply()

    var deviceId: String
        get() = prefs.getString("device_id", "") ?: ""
        set(value) = prefs.edit().putString("device_id", value).apply()

    var darkTheme: Boolean
        get() = prefs.getBoolean("dark_theme", true)
        set(value) = prefs.edit().putBoolean("dark_theme", value).apply()

    var showTokenSpeed: Boolean
        get() = prefs.getBoolean("show_token_speed", true)
        set(value) = prefs.edit().putBoolean("show_token_speed", value).apply()

    fun isPaired(): Boolean = hostUrl.isNotBlank() && token.isNotBlank()

    fun clearPairing() {
        prefs.edit().remove("bearer_token").remove("device_id").apply()
    }
}
