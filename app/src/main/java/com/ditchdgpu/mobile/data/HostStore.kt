package com.ditchdgpu.mobile.data

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import com.ditchdgpu.mobile.ui.theme.ThemeMode
import org.json.JSONArray
import org.json.JSONObject
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

class HostStore(context: Context) {
    private val prefs = context.getSharedPreferences("ditch_host", Context.MODE_PRIVATE)
    private val keyAlias = "ditch_companion_token_key"

    private fun getOrCreateKey(): SecretKey {
        val ks = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        val existing = ks.getKey(keyAlias, null) as? SecretKey
        if (existing != null) return existing
        val gen = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        val spec = KeyGenParameterSpec.Builder(
            keyAlias,
            KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
        )
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .build()
        gen.init(spec)
        return gen.generateKey()
    }

    private fun encryptSecret(plain: String): String {
        if (plain.isEmpty()) return ""
        return runCatching {
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.ENCRYPT_MODE, getOrCreateKey())
            val iv = Base64.encodeToString(cipher.iv, Base64.NO_WRAP)
            val ct = Base64.encodeToString(cipher.doFinal(plain.toByteArray(Charsets.UTF_8)), Base64.NO_WRAP)
            "enc:$iv:$ct"
        }.getOrElse { "" }
    }

    private fun decryptSecret(stored: String): String {
        if (stored.isEmpty()) return ""
        if (!stored.startsWith("enc:")) {
            // Migrate legacy plaintext token into encrypted storage on first read.
            val encrypted = encryptSecret(stored)
            if (encrypted.isNotEmpty()) {
                prefs.edit().putString("bearer_token", encrypted).apply()
            }
            return stored
        }
        val parts = stored.split(":")
        if (parts.size != 3) return ""
        return runCatching {
            val iv = Base64.decode(parts[1], Base64.NO_WRAP)
            val ct = Base64.decode(parts[2], Base64.NO_WRAP)
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.DECRYPT_MODE, getOrCreateKey(), GCMParameterSpec(128, iv))
            String(cipher.doFinal(ct), Charsets.UTF_8)
        }.getOrDefault("")
    }

    var hostUrl: String
        get() = prefs.getString("host_url", "") ?: ""
        set(value) = prefs.edit().putString("host_url", value.trim().trimEnd('/')).apply()

    var token: String
        get() = decryptSecret(prefs.getString("bearer_token", "") ?: "")
        set(value) {
            val encoded = if (value.isEmpty()) "" else encryptSecret(value)
            prefs.edit().putString("bearer_token", encoded).apply()
        }

    var deviceId: String
        get() = prefs.getString("device_id", "") ?: ""
        set(value) = prefs.edit().putString("device_id", value).apply()

    var selectedProject: String
        get() = prefs.getString("selected_project", "") ?: ""
        set(value) = prefs.edit().putString("selected_project", value).apply()

    var themeMode: ThemeMode
        get() = runCatching { ThemeMode.valueOf(prefs.getString("theme_mode", "Dark") ?: "Dark") }.getOrDefault(ThemeMode.Dark)
        set(value) = prefs.edit().putString("theme_mode", value.name).apply()

    var syntaxThemeId: String
        get() = prefs.getString("syntax_theme_id", "ditch") ?: "ditch"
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

    var modelToggles: Map<String, Boolean>
        get() = runCatching {
            val raw = prefs.getString("model_toggles_json", "{}") ?: "{}"
            val obj = JSONObject(raw)
            obj.keys().asSequence().associateWith { obj.optBoolean(it, true) }
        }.getOrDefault(emptyMap())
        set(value) {
            val obj = JSONObject()
            value.forEach { (k, v) -> obj.put(k, v) }
            prefs.edit().putString("model_toggles_json", obj.toString()).apply()
        }

    var openSessionIds: Set<String>
        get() = runCatching {
            val arr = JSONArray(prefs.getString("open_session_ids", "[]") ?: "[]")
            (0 until arr.length()).mapNotNull { arr.optString(it).takeIf(String::isNotBlank) }.toSet()
        }.getOrDefault(emptySet())
        set(value) {
            val arr = JSONArray()
            value.forEach { arr.put(it) }
            prefs.edit().putString("open_session_ids", arr.toString()).apply()
        }

    var callHistory: List<String>
        get() = runCatching {
            val arr = JSONArray(prefs.getString("call_history", "[]") ?: "[]")
            (0 until arr.length()).mapNotNull { arr.optString(it).takeIf(String::isNotBlank) }
        }.getOrDefault(emptyList())
        set(value) {
            val arr = JSONArray()
            value.takeLast(50).forEach { arr.put(it) }
            prefs.edit().putString("call_history", arr.toString()).apply()
        }

    fun getFlag(key: String, default: Boolean = true): Boolean = prefs.getBoolean("flag_$key", default)
    fun setFlag(key: String, value: Boolean) = prefs.edit().putBoolean("flag_$key", value).apply()

    fun isPaired(): Boolean = hostUrl.isNotBlank() && token.isNotBlank()

    fun clearPairing() {
        prefs.edit().remove("bearer_token").remove("device_id").apply()
    }
}
