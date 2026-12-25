package com.ditchdgpu.mobile.data

import android.content.Context
import com.ditchdgpu.mobile.ui.theme.ThemeMode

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

    var selectedProject: String
        get() = prefs.getString("selected_project", "capstone") ?: "capstone"
        set(value) = prefs.edit().putString("selected_project", value).apply()

    var themeMode: ThemeMode
        get() = runCatching { ThemeMode.valueOf(prefs.getString("theme_mode", "Dark") ?: "Dark") }.getOrDefault(ThemeMode.Dark)
        set(value) = prefs.edit().putString("theme_mode", value.name).apply()

    var syntaxThemeId: String
        get() = prefs.getString("syntax_theme_id", "opencode") ?: "opencode"
        set(value) = prefs.edit().putString("syntax_theme_id", value).apply()

    var languageCode: String
        get() = prefs.getString("language_code", "system") ?: "system"
        set(value) = prefs.edit().putString("language_code", value).apply()

    var verbosity: VerbosityLevel
        get() = runCatching { VerbosityLevel.valueOf(prefs.getString("verbosity", "Low") ?: "Low") }.getOrDefault(VerbosityLevel.Low)
        set(value) = prefs.edit().putString("verbosity", value.name).apply()

    var modelFilterMode: ModelFilterMode
        get() = runCatching { ModelFilterMode.valueOf(prefs.getString("model_filter_mode", "Hide") ?: "Hide") }.getOrDefault(ModelFilterMode.Hide)
        set(value) = prefs.edit().putString("model_filter_mode", value.name).apply()

    var slowMotion: SlowMotionScale
        get() = runCatching { SlowMotionScale.valueOf(prefs.getString("slow_motion", "Normal") ?: "Normal") }.getOrDefault(SlowMotionScale.Normal)
        set(value) = prefs.edit().putString("slow_motion", value.name).apply()

    var returnKeySends: Boolean
        get() = prefs.getBoolean("return_key_sends", true)
        set(value) = prefs.edit().putBoolean("return_key_sends", value).apply()

    var agentSelection: Boolean
        get() = prefs.getBoolean("agent_selection", true)
        set(value) = prefs.edit().putBoolean("agent_selection", value).apply()

    var dictation: Boolean
        get() = prefs.getBoolean("dictation", true)
        set(value) = prefs.edit().putBoolean("dictation", value).apply()

    var showThinking: Boolean
        get() = prefs.getBoolean("show_thinking", true)
        set(value) = prefs.edit().putBoolean("show_thinking", value).apply()

    var groupBy: String
        get() = prefs.getString("group_by", "None") ?: "None"
        set(value) = prefs.edit().putString("group_by", value).apply()

    var openSessionsPinned: Boolean
        get() = prefs.getBoolean("open_sessions_pinned", true)
        set(value) = prefs.edit().putBoolean("open_sessions_pinned", value).apply()

    var enableVoice: Boolean
        get() = prefs.getBoolean("enable_voice", false)
        set(value) = prefs.edit().putBoolean("enable_voice", value).apply()

    var notificationsEnabled: Boolean
        get() = prefs.getBoolean("notifications_enabled", true)
        set(value) = prefs.edit().putBoolean("notifications_enabled", value).apply()

    var notifyAbout: String
        get() = prefs.getString("notify_about", "Everything") ?: "Everything"
        set(value) = prefs.edit().putString("notify_about", value).apply()

    var showTokenSpeed: Boolean
        get() = prefs.getBoolean("show_token_speed", true)
        set(value) = prefs.edit().putBoolean("show_token_speed", value).apply()

    var soundVolume: Float
        get() = prefs.getFloat("sound_volume", 0.7f)
        set(value) = prefs.edit().putFloat("sound_volume", value).apply()

    fun getFlag(key: String, default: Boolean = true): Boolean = prefs.getBoolean("flag_$key", default)
    fun setFlag(key: String, value: Boolean) = prefs.edit().putBoolean("flag_$key", value).apply()

    fun isPaired(): Boolean = hostUrl.isNotBlank() && token.isNotBlank()

    fun clearPairing() {
        prefs.edit().remove("bearer_token").remove("device_id").apply()
    }
}
