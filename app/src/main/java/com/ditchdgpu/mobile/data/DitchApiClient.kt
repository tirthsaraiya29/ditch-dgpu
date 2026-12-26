package com.ditchdgpu.mobile.data

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.isActive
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
import java.net.URLEncoder
import java.util.concurrent.TimeUnit
import kotlin.coroutines.resume
import kotlinx.coroutines.suspendCancellableCoroutine

class DitchApiClient(private val baseUrlProvider: () -> String, private val tokenProvider: () -> String) {
    private val jsonType = "application/json; charset=utf-8".toMediaType()
    private val http = OkHttpClient.Builder()
        .connectTimeout(5, TimeUnit.SECONDS)
        .readTimeout(30, TimeUnit.SECONDS)
        .build()

    private fun base() = baseUrlProvider().trim().trimEnd('/')

    private fun req(path: String): Request.Builder {
        val b = Request.Builder().url("${base()}$path").header("X-Ditch-Client", "android")
        val token = tokenProvider()
        if (token.isNotBlank()) {
            b.header("Authorization", "Bearer $token")
        }
        return b
    }

    private fun <T> executeLogged(method: String, path: String, request: Request, block: (Response) -> T): T {
        val started = System.currentTimeMillis()
        return try {
            http.newCall(request).execute().use { resp ->
                val dur = System.currentTimeMillis() - started
                DiagnosticsLog.recordNetwork(method, path, resp.code, dur, if (resp.isSuccessful) null else resp.message)
                block(resp)
            }
        } catch (err: Throwable) {
            val dur = System.currentTimeMillis() - started
            DiagnosticsLog.recordNetwork(method, path, 0, dur, err.message)
            DiagnosticsLog.record("E", "API", "$method $path failed: ${err.message}")
            throw err
        }
    }

    suspend fun pairComplete(url: String, code: String, deviceName: String): Pair<String, String> =
        withContext(Dispatchers.IO) {
            val clean = url.trim().trimEnd('/')
            val body = JSONObject()
                .put("code", code.trim())
                .put("device_name", deviceName.trim())
                .toString()
                .toRequestBody(jsonType)
            val request = Request.Builder()
                .url("$clean/v1/pair/complete")
                .header("X-Ditch-Client", "android")
                .post(body)
                .build()
            executeLogged("POST", "/v1/pair/complete", request) { resp ->
                val text = resp.body?.string().orEmpty()
                if (!resp.isSuccessful) error("Pairing failed (${resp.code}): $text")
                val obj = JSONObject(text)
                obj.getString("device_id") to obj.getString("token")
            }
        }

    suspend fun listSessions(): List<DitchSession> = withContext(Dispatchers.IO) {
        executeLogged("GET", "/v1/sessions", req("/v1/sessions").get().build()) { resp ->
            val text = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) error("Sessions failed (${resp.code}): $text")
            val arr = JSONArray(text)
            (0 until arr.length()).map { parseSession(arr.getJSONObject(it)) }
        }
    }

    suspend fun getSession(id: String): DitchSession = withContext(Dispatchers.IO) {
        val path = "/v1/sessions/$id"
        executeLogged("GET", path, req(path).get().build()) { resp ->
            val text = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) error("Session load failed (${resp.code}): $text")
            parseSession(JSONObject(text))
        }
    }

    suspend fun createSession(mode: String): DitchSession = withContext(Dispatchers.IO) {
        val body = JSONObject().put("agent_mode", mode).toString().toRequestBody(jsonType)
        executeLogged("POST", "/v1/sessions", req("/v1/sessions").post(body).build()) { resp ->
            val text = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) error("Create session failed (${resp.code}): $text")
            parseSession(JSONObject(text))
        }
    }

    suspend fun deleteSession(id: String) = withContext(Dispatchers.IO) {
        val path = "/v1/sessions/$id"
        executeLogged("DELETE", path, req(path).delete().build()) { resp ->
            if (!resp.isSuccessful && resp.code != 404) error("Delete failed (${resp.code})")
        }
    }

    suspend fun sendMessage(
        sessionId: String,
        content: String,
        mode: String,
        attachments: List<String> = emptyList(),
    ) = withContext(Dispatchers.IO) {
        val path = "/v1/sessions/$sessionId/messages"
        val body = JSONObject()
            .put("content", content)
            .put("agent_mode", mode)
            .put("attachments", JSONArray(attachments))
            .toString()
            .toRequestBody(jsonType)
        executeLogged("POST", path, req(path).post(body).build()) { resp ->
            if (!resp.isSuccessful) error("Send failed (${resp.code}): ${resp.body?.string().orEmpty()}")
        }
    }

    suspend fun abortSession(sessionId: String) = withContext(Dispatchers.IO) {
        val path = "/v1/sessions/$sessionId/abort"
        val body = "{}".toRequestBody(jsonType)
        executeLogged("POST", path, req(path).post(body).build()) { resp ->
            if (!resp.isSuccessful) error("Abort failed (${resp.code})")
        }
    }

    suspend fun updateSessionMode(sessionId: String, mode: String) = withContext(Dispatchers.IO) {
        val path = "/v1/sessions/$sessionId"
        val body = JSONObject().put("agent_mode", mode).toString().toRequestBody(jsonType)
        executeLogged("PATCH", path, req(path).patch(body).build()) { resp ->
            if (!resp.isSuccessful) error("Mode update failed (${resp.code})")
        }
    }

    suspend fun listModels(): ModelCatalog = withContext(Dispatchers.IO) {
        executeLogged("GET", "/v1/models", req("/v1/models").get().build()) { resp ->
            val text = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) error("Models failed (${resp.code}): $text")
            val obj = JSONObject(text)
            val arr = obj.optJSONArray("models") ?: JSONArray()
            val models = (0 until arr.length()).mapNotNull { idx ->
                val item = arr.getJSONObject(idx)
                item.optString("id").ifBlank { item.optString("name") }.takeIf { it.isNotBlank() }
            }
            ModelCatalog(
                activeModel = obj.optString("active_model", "ditch-local"),
                endpoint = obj.optString("endpoint", ""),
                models = models,
                error = if (obj.has("error") && !obj.isNull("error")) obj.optString("error") else null,
            )
        }
    }

    suspend fun listProjects(): List<ProjectItem> = withContext(Dispatchers.IO) {
        executeLogged("GET", "/v1/projects", req("/v1/projects").get().build()) { resp ->
            val text = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) error("Projects failed (${resp.code}): $text")
            val obj = JSONObject(text)
            val arr = obj.optJSONArray("projects") ?: JSONArray()
            (0 until arr.length()).map { idx ->
                val item = arr.getJSONObject(idx)
                val p = item.optString("path")
                ProjectItem(
                    id = p,
                    name = item.optString("name").ifBlank { p },
                    path = p,
                    branch = item.optString("branch").ifBlank { "no git" },
                )
            }
        }
    }

    suspend fun selectProject(path: String) = withContext(Dispatchers.IO) {
        val body = JSONObject().put("path", path.trim()).toString().toRequestBody(jsonType)
        executeLogged("POST", "/v1/projects/select", req("/v1/projects/select").post(body).build()) { resp ->
            if (!resp.isSuccessful) error("Project select failed (${resp.code}): ${resp.body?.string().orEmpty()}")
        }
    }

    suspend fun listFiles(query: String = ""): List<String> = withContext(Dispatchers.IO) {
        val path = if (query.isBlank()) "/v1/files" else "/v1/files?q=${URLEncoder.encode(query.trim(), "UTF-8")}"
        executeLogged("GET", path, req(path).get().build()) { resp ->
            val text = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) error("Files failed (${resp.code}): $text")
            val arr = JSONArray(text)
            (0 until arr.length()).mapNotNull { arr.optString(it).takeIf(String::isNotBlank) }
        }
    }

    suspend fun updateConfig(patch: JSONObject) = withContext(Dispatchers.IO) {
        val body = patch.toString().toRequestBody(jsonType)
        executeLogged("PATCH", "/v1/config", req("/v1/config").patch(body).build()) { resp ->
            if (!resp.isSuccessful) error("Config update failed (${resp.code}): ${resp.body?.string().orEmpty()}")
        }
    }

    suspend fun selectModel(model: String, sessionId: String?) = withContext(Dispatchers.IO) {
        updateConfig(JSONObject().put("model", model))
        if (sessionId != null) {
            val path = "/v1/sessions/$sessionId"
            val s = JSONObject().put("model", model).toString().toRequestBody(jsonType)
            executeLogged("PATCH", path, req(path).patch(s).build()) { resp ->
                if (!resp.isSuccessful) error("Session model update failed (${resp.code})")
            }
        }
    }

    suspend fun telemetry(): HostTelemetry = withContext(Dispatchers.IO) {
        executeLogged("GET", "/v1/telemetry", req("/v1/telemetry").get().build()) { resp ->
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
        executeLogged("GET", "/v1/approvals", req("/v1/approvals").get().build()) { resp ->
            val text = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) error("Approvals failed (${resp.code}): $text")
            val arr = JSONArray(text)
            (0 until arr.length()).map { parseApproval(arr.getJSONObject(it)) }
        }
    }

    suspend fun decideApproval(id: String, approved: Boolean, sha256: String) = withContext(Dispatchers.IO) {
        val path = "/v1/approvals/$id/decide"
        val body = JSONObject()
            .put("approved", approved)
            .put("args_sha256", sha256)
            .toString()
            .toRequestBody(jsonType)
        executeLogged("POST", path, req(path).post(body).build()) { resp ->
            if (!resp.isSuccessful) error("Approval decision failed (${resp.code})")
        }
    }

    fun events(): Flow<HostEvent> = callbackFlow {
        var backoffMs = 1_000L
        while (currentCoroutineContext().isActive) {
            val rawBase = base()
            val wsUrl = if (rawBase.startsWith("https://")) {
                rawBase.replaceFirst("https://", "wss://")
            } else {
                // nosemgrep: javascript.lang.security.detect-insecure-websocket.detect-insecure-websocket -- local LAN companion pairing uses authenticated bearer tokens; remote hosts use https/wss.
                rawBase.replaceFirst("http://", "ws://")
            } + "/v1/ws"
            val request = Request.Builder().url(wsUrl)
                .header("X-Ditch-Client", "android")
                .apply {
                    val t = tokenProvider()
                    if (t.isNotBlank()) header("Authorization", "Bearer $t")
                }
                .build()
            val gotReady = suspendCancellableCoroutine<Boolean> { cont ->
                var sawReady = false
                val ws = http.newWebSocket(request, object : WebSocketListener() {
                    override fun onMessage(webSocket: WebSocket, text: String) {
                        parseEvent(text)?.let { ev ->
                            if (ev is HostEvent.Ready) sawReady = true
                            trySend(ev)
                        }
                    }

                    override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
                        DiagnosticsLog.record("W", "WS", "Disconnected: ${t.message}")
                        trySend(HostEvent.Error(null, t.message ?: "WebSocket disconnected"))
                        if (cont.isActive) cont.resume(sawReady)
                    }

                    override fun onClosed(webSocket: WebSocket, code: Int, reason: String) {
                        if (cont.isActive) cont.resume(sawReady)
                    }
                })
                cont.invokeOnCancellation { ws.close(1000, "cancelled") }
            }
            if (!currentCoroutineContext().isActive) break
            backoffMs = if (gotReady) 1_000L else (backoffMs * 2L).coerceAtMost(30_000L)
            delay(backoffMs)
        }
        awaitClose { }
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
        val projectPath = if (o.isNull("project_path")) "" else o.optString("project_path", "")
        val projectName = projectPath.replace('\\', '/').trimEnd('/').substringAfterLast('/').ifBlank { "" }
        val preview = parsedMsgs.lastOrNull()?.content?.lines()?.firstOrNull()?.take(80).orEmpty()
        return DitchSession(
            id = o.getString("id"),
            title = o.optString("title", "New session"),
            agentMode = o.optString("agent_mode", "build"),
            model = if (o.isNull("model")) null else o.optString("model"),
            messages = parsedMsgs,
            project = projectName,
            preview = preview,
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
            "session_deleted" -> HostEvent.SessionDeleted(o.getString("session_id"))
            "approval_requested" -> HostEvent.ApprovalRequested(parseApproval(o.getJSONObject("approval")))
            "approval_resolved" -> HostEvent.ApprovalResolved(o.getString("approval_id"))
            "error" -> HostEvent.Error(
                if (o.isNull("session_id")) null else o.optString("session_id"),
                o.optString("message"),
            )
            else -> null
        }
    }.onFailure { err ->
        DiagnosticsLog.record("W", "WS", "Event parse failed: ${err.message}")
    }.getOrNull()
}
