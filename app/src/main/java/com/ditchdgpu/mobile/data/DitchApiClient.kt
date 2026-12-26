package com.ditchdgpu.mobile.data

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.withContext
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import org.json.JSONArray
import org.json.JSONObject
import java.util.concurrent.TimeUnit

class DitchApiClient(private val baseUrlProvider: () -> String, private val tokenProvider: () -> String) {
    private val jsonType = "application/json; charset=utf-8".toMediaType()
    private val http = OkHttpClient.Builder()
        .connectTimeout(5, TimeUnit.SECONDS)
        .readTimeout(30, TimeUnit.SECONDS)
        .build()

    private fun base() = baseUrlProvider().trim().trimEnd('/')

    private fun req(path: String): Request.Builder {
        val b = Request.Builder().url("${base()}$path")
        val token = tokenProvider()
        if (token.isNotBlank()) {
            b.header("Authorization", "Bearer $token")
        }
        return b
    }

    suspend fun pairComplete(url: String, code: String, deviceName: String): Pair<String, String> =
        withContext(Dispatchers.IO) {
            val clean = url.trim().trimEnd('/')
            val body = JSONObject()
                .put("code", code.trim())
                .put("device_name", deviceName.trim())
                .toString()
                .toRequestBody(jsonType)
            val request = Request.Builder().url("$clean/v1/pair/complete").post(body).build()
            http.newCall(request).execute().use { resp ->
                val text = resp.body?.string().orEmpty()
                if (!resp.isSuccessful) error("Pairing failed (${resp.code}): $text")
                val obj = JSONObject(text)
                obj.getString("device_id") to obj.getString("token")
            }
        }

    suspend fun listSessions(): List<DitchSession> = withContext(Dispatchers.IO) {
        http.newCall(req("/v1/sessions").get().build()).execute().use { resp ->
            val text = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) error("Sessions failed (${resp.code}): $text")
            val arr = JSONArray(text)
            (0 until arr.length()).map { parseSession(arr.getJSONObject(it)) }
        }
    }

    suspend fun getSession(id: String): DitchSession = withContext(Dispatchers.IO) {
        http.newCall(req("/v1/sessions/$id").get().build()).execute().use { resp ->
            val text = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) error("Session load failed (${resp.code}): $text")
            parseSession(JSONObject(text))
        }
    }

    suspend fun createSession(mode: String): DitchSession = withContext(Dispatchers.IO) {
        val body = JSONObject().put("agent_mode", mode).toString().toRequestBody(jsonType)
        http.newCall(req("/v1/sessions").post(body).build()).execute().use { resp ->
            val text = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) error("Create session failed (${resp.code}): $text")
            parseSession(JSONObject(text))
        }
    }

    suspend fun deleteSession(id: String) = withContext(Dispatchers.IO) {
        http.newCall(req("/v1/sessions/$id").delete().build()).execute().use { resp ->
            if (!resp.isSuccessful && resp.code != 404) error("Delete failed (${resp.code})")
        }
    }

    suspend fun sendMessage(sessionId: String, content: String, mode: String) = withContext(Dispatchers.IO) {
        val body = JSONObject()
            .put("content", content)
            .put("agent_mode", mode)
            .toString()
            .toRequestBody(jsonType)
        http.newCall(req("/v1/sessions/$sessionId/messages").post(body).build()).execute().use { resp ->
            if (!resp.isSuccessful) error("Send failed (${resp.code}): ${resp.body?.string().orEmpty()}")
        }
    }

    suspend fun abortSession(sessionId: String) = withContext(Dispatchers.IO) {
        val body = "{}".toRequestBody(jsonType)
        http.newCall(req("/v1/sessions/$sessionId/abort").post(body).build()).execute().use { }
    }

    suspend fun updateSessionMode(sessionId: String, mode: String) = withContext(Dispatchers.IO) {
        val body = JSONObject().put("agent_mode", mode).toString().toRequestBody(jsonType)
        http.newCall(req("/v1/sessions/$sessionId").patch(body).build()).execute().use { }
    }

    suspend fun listModels(): ModelCatalog = withContext(Dispatchers.IO) {
        http.newCall(req("/v1/models").get().build()).execute().use { resp ->
            val text = resp.body?.string().orEmpty()
            val obj = JSONObject(text)
            val arr = obj.optJSONArray("models") ?: JSONArray()
            val models = (0 until arr.length()).mapNotNull { idx ->
                val item = arr.getJSONObject(idx)
                item.optString("id").ifBlank { item.optString("name") }.takeIf { it.isNotBlank() }
            }
            ModelCatalog(
                activeModel = obj.optString("active_model", "local-model"),
                endpoint = obj.optString("endpoint", ""),
                models = models,
                error = if (obj.has("error") && !obj.isNull("error")) obj.optString("error") else null,
            )
        }
    }

    suspend fun selectModel(model: String, sessionId: String?) = withContext(Dispatchers.IO) {
        val cfg = JSONObject().put("model", model).toString().toRequestBody(jsonType)
        http.newCall(req("/v1/config").patch(cfg).build()).execute().use { resp ->
            if (!resp.isSuccessful) error("Model update failed (${resp.code})")
        }
        if (sessionId != null) {
            val s = JSONObject().put("model", model).toString().toRequestBody(jsonType)
            http.newCall(req("/v1/sessions/$sessionId").patch(s).build()).execute().use { }
        }
    }

    suspend fun telemetry(): HostTelemetry = withContext(Dispatchers.IO) {
        http.newCall(req("/v1/telemetry").get().build()).execute().use { resp ->
            val text = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) error("Telemetry failed (${resp.code})")
            val o = JSONObject(text)
            HostTelemetry(
                cpuUsagePercent = if (o.isNull("cpu_usage_percent")) null else o.optDouble("cpu_usage_percent"),
                cpuCores = o.optInt("cpu_cores", 0),
                memoryUsedMib = o.optLong("memory_used_mib", 0),
                memoryTotalMib = o.optLong("memory_total_mib", 0),
                batteryPercent = if (o.isNull("battery_percent")) null else o.optInt("battery_percent"),
                onAcPower = if (o.isNull("on_ac_power")) null else o.optBoolean("on_ac_power"),
                maxTempCelsius = if (o.isNull("max_temp_celsius")) null else o.optDouble("max_temp_celsius"),
                inferenceEndpoint = o.optString("inference_endpoint", ""),
                inferenceReachable = o.optBoolean("inference_reachable", false),
                activeModel = if (o.isNull("active_model")) null else o.optString("active_model"),
            )
        }
    }

    suspend fun pendingApprovals(): List<PendingApprovalItem> = withContext(Dispatchers.IO) {
        http.newCall(req("/v1/approvals").get().build()).execute().use { resp ->
            val text = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) return@use emptyList()
            val arr = JSONArray(text)
            (0 until arr.length()).map { parseApproval(arr.getJSONObject(it)) }
        }
    }

    suspend fun decideApproval(id: String, approved: Boolean, sha256: String) = withContext(Dispatchers.IO) {
        val body = JSONObject()
            .put("approved", approved)
            .put("args_sha256", sha256)
            .toString()
            .toRequestBody(jsonType)
        http.newCall(req("/v1/approvals/$id/decide").post(body).build()).execute().use { resp ->
            if (!resp.isSuccessful) error("Approval decision failed (${resp.code})")
        }
    }

    fun events(): Flow<HostEvent> = callbackFlow {
        val rawBase = base()
        val wsUrl = if (rawBase.startsWith("https://")) {
            rawBase.replaceFirst("https://", "wss://")
        } else {
            // nosemgrep: javascript.lang.security.detect-insecure-websocket.detect-insecure-websocket -- local LAN companion pairing uses authenticated bearer tokens; remote hosts use https/wss.
            rawBase.replaceFirst("http://", "ws://")
        } + "/v1/ws"
        val request = Request.Builder().url(wsUrl)
            .apply {
                val t = tokenProvider()
                if (t.isNotBlank()) header("Authorization", "Bearer $t")
            }
            .build()
        val ws = http.newWebSocket(request, object : WebSocketListener() {
            override fun onMessage(webSocket: WebSocket, text: String) {
                parseEvent(text)?.let { trySend(it) }
            }
            override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
                trySend(HostEvent.Error(null, t.message ?: "WebSocket disconnected"))
                close()
            }
            override fun onClosed(webSocket: WebSocket, code: Int, reason: String) {
                close()
            }
        })
        awaitClose { ws.close(1000, "closed") }
    }

    private fun parseSession(o: JSONObject): DitchSession {
        val msgs = o.optJSONArray("messages") ?: JSONArray()
        val parsedMsgs = (0 until msgs.length()).map { i ->
            val m = msgs.getJSONObject(i)
            val partsArr = m.optJSONArray("parts") ?: JSONArray()
            val parts = (0 until partsArr.length()).map { j ->
                val p = partsArr.getJSONObject(j)
                when (p.optString("kind")) {
                    "reasoning" -> DitchMessagePart(kind = "reasoning", text = p.optString("text"))
                    "error" -> DitchMessagePart(kind = "error", text = p.optString("message"))
                    "tool_call" -> DitchMessagePart(
                        kind = "tool_call",
                        toolId = p.optString("id"),
                        toolName = p.optString("name"),
                        status = p.optString("status"),
                        output = if (p.isNull("output")) null else p.optString("output"),
                        diff = if (p.isNull("diff")) null else p.optString("diff"),
                        durationMs = if (p.isNull("duration_ms")) null else p.optLong("duration_ms"),
                    )
                    else -> DitchMessagePart(kind = "text", text = p.optString("text"))
                }
            }
            val meta = m.optJSONObject("meta")
            DitchMessage(
                id = m.optString("id"),
                role = m.optString("role"),
                content = m.optString("content"),
                parts = parts,
                model = meta?.takeIf { !it.isNull("model") }?.optString("model"),
                tokensPerSec = meta?.takeIf { !it.isNull("tokens_per_sec") }?.optDouble("tokens_per_sec"),
            )
        }
        return DitchSession(
            id = o.getString("id"),
            title = o.optString("title", "New session"),
            agentMode = o.optString("agent_mode", "build"),
            model = if (o.isNull("model")) null else o.optString("model"),
            messages = parsedMsgs,
        )
    }

    private fun parseApproval(o: JSONObject) = PendingApprovalItem(
        id = o.getString("id"),
        sessionId = o.getString("session_id"),
        toolName = o.optString("tool_name"),
        summary = o.optString("summary"),
        argsJson = o.optString("args_json"),
        argsSha256 = o.optString("args_sha256"),
        diffPreview = if (o.isNull("diff_preview")) null else o.optString("diff_preview"),
        expiresAtUnixMs = o.optLong("expires_at_unix_ms", 0L),
    )

    private fun parseEvent(raw: String): HostEvent? = runCatching {
        val o = JSONObject(raw)
        when (o.optString("type")) {
            "ready" -> HostEvent.Ready
            "message_delta" -> HostEvent.MessageDelta(o.getString("session_id"), o.getString("delta"))
            "reasoning_delta" -> HostEvent.ReasoningDelta(o.getString("session_id"), o.getString("delta"))
            "tool_updated" -> HostEvent.ToolUpdated(
                sessionId = o.getString("session_id"),
                toolCallId = o.getString("tool_call_id"),
                name = o.optString("name"),
                status = o.optString("status"),
                output = if (o.isNull("output")) null else o.optString("output"),
                diff = if (o.isNull("diff")) null else o.optString("diff"),
            )
            "message_completed" -> HostEvent.MessageCompleted(o.getString("session_id"))
            "approval_requested" -> HostEvent.ApprovalRequested(parseApproval(o.getJSONObject("approval")))
            "approval_resolved" -> HostEvent.ApprovalResolved(o.getString("approval_id"))
            "error" -> HostEvent.Error(
                if (o.isNull("session_id")) null else o.optString("session_id"),
                o.optString("message"),
            )
            else -> null
        }
    }.getOrNull()
}
