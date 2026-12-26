package com.ditchdgpu.mobile.ui

import android.app.Application
import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import android.media.AudioManager
import android.media.ToneGenerator
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.ditchdgpu.mobile.data.*
import com.ditchdgpu.mobile.ui.theme.ThemeMode
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import org.json.JSONObject
import java.net.URI

data class UiState(
    val serverId: String = AppDefaults.defaultServerId,
    val endpointHint: String = AppDefaults.defaultEndpointHint,
    val hostUrl: String = "",
    val isPaired: Boolean = false,
    val connectionState: ServerConnectionState = ServerConnectionState.Reconnecting,
    val isLoading: Boolean = false,
    val isBusy: Boolean = false,
    // Appearance & locale
    val themeMode: ThemeMode = ThemeMode.Dark,
    val syntaxThemeId: String = "ditch",
    val languageCode: String = "system",
    // Workspace
    val projects: List<ProjectItem> = emptyList(),
    val selectedProject: String = "",
    val sessions: List<DitchSession> = emptyList(),
    val activeSession: DitchSession? = null,
    val selectedAgent: String = "Build",
    val selectedModel: String = "Not selected",
    val availableModels: List<String> = emptyList(),
    val availableFiles: List<String> = emptyList(),
    val attachments: List<String> = emptyList(),
    val openSessionIds: Set<String> = emptySet(),
    val callHistory: List<String> = emptyList(),
    val previewLinksInApp: Boolean = true,
    val modelsLoading: Boolean = false,
    val streamingText: String = "",
    val streamingReasoning: String = "",
    val liveTools: List<DitchMessagePart> = emptyList(),
    val modelsCatalog: ModelCatalog? = null,
    val telemetry: HostTelemetry? = null,
    val pendingApprovals: List<PendingApprovalItem> = emptyList(),
    val errorMessage: String? = null,
    val statusNotice: String? = null,
    // Sessions settings
    val returnKeySends: Boolean = true,
    val agentSelection: Boolean = true,
    val dictation: Boolean = true,
    val verbosity: VerbosityLevel = VerbosityLevel.Low,
    val showThinking: Boolean = true,
    val groupBy: String = "None",
    val openSessionsPinned: Boolean = true,
    val showTokenSpeed: Boolean = true,
    // Connections, Models, Voice, Notifications
    val connectionsLoading: Boolean = false,
    val connections: List<ConnectionEntry> = emptyList(),
    val modelFilterMode: ModelFilterMode = ModelFilterMode.Hide,
    val modelToggles: Map<String, Boolean> = emptyMap(),
    val enableVoice: Boolean = false,
    val notificationsEnabled: Boolean = true,
    val notifyAbout: String = "Everything",
    // Experimental
    val hideUnusedModels: Boolean = true,
    val autoAcceptPermissions: Boolean = false,
    val backgroundCallShortcut: Boolean = true,
    val sessionDelegator: Boolean = true,
    val shareScreenWithAgents: Boolean = false,
    val inboxSidebar: Boolean = true,
    val sessionListOptions: Boolean = true,
    val sessionLiveUpdates: Boolean = true,
    val soundEffects: Boolean = true,
    val openLinksByServerAddress: Boolean = true,
    val soundVolume: Float = 0.7f,
    val sendSound: Boolean = true,
    // Developer
    val recordDiagnostics: Boolean = true,
    val demoCallAudio: Boolean = false,
    val liveTuning: Boolean = false,
    val motionMaster: Boolean = true,
    val slowMotion: SlowMotionScale = SlowMotionScale.Normal,
    val performanceHud: Boolean = false,
    val layoutBounds: Boolean = false,
) {
    val experimentalSummary: String
        get() {
            val all = listOf(
                hideUnusedModels, autoAcceptPermissions, backgroundCallShortcut,
                sessionDelegator, shareScreenWithAgents, inboxSidebar,
                sessionListOptions, sessionLiveUpdates, soundEffects,
                openLinksByServerAddress, sendSound,
            )
            val onCount = all.count { it }
            return when (onCount) {
                all.size -> "All On"
                0 -> "Off"
                else -> "$onCount On"
            }
        }

    val developerSummary: String
        get() = if (recordDiagnostics || liveTuning || performanceHud || layoutBounds) "On" else "Off"
}

class AppViewModel(application: Application) : AndroidViewModel(application) {
    val store = HostStore(application)
    private val client = DitchApiClient({ store.hostUrl }, { store.token })
    private var wsJob: Job? = null
    private var toneGenerator: ToneGenerator? = null
    private var lastToneVolume: Int = -1

    private fun deriveServerId(hostUrl: String, deviceId: String): String {
        if (deviceId.isNotBlank()) return deviceId
        return runCatching { URI(hostUrl).host }.getOrNull()?.takeIf { it.isNotBlank() }
            ?: AppDefaults.defaultServerId
    }

    private val _state = MutableStateFlow(
        UiState(
            serverId = if (store.isPaired()) deriveServerId(store.hostUrl, store.deviceId) else AppDefaults.defaultServerId,
            hostUrl = store.hostUrl,
            isPaired = store.isPaired(),
            connectionState = if (store.isPaired()) ServerConnectionState.Reconnecting else ServerConnectionState.Offline,
            themeMode = store.themeMode,
            syntaxThemeId = store.syntaxThemeId,
            languageCode = store.languageCode,
            selectedProject = store.selectedProject,
            returnKeySends = store.returnKeySends,
            agentSelection = store.agentSelection,
            dictation = store.dictation,
            verbosity = store.verbosity,
            showThinking = store.showThinking,
            groupBy = store.groupBy,
            openSessionsPinned = store.openSessionsPinned,
            showTokenSpeed = store.showTokenSpeed,
            modelFilterMode = store.modelFilterMode,
            enableVoice = store.enableVoice,
            notificationsEnabled = store.notificationsEnabled,
            notifyAbout = store.notifyAbout,
            slowMotion = store.slowMotion,
            soundVolume = store.soundVolume,
            modelToggles = store.modelToggles,
            openSessionIds = store.openSessionIds,
            callHistory = store.callHistory,
            previewLinksInApp = store.getFlag("previewLinksInApp", true),
            hideUnusedModels = store.getFlag("hideUnusedModels", true),
            autoAcceptPermissions = store.getFlag("autoAcceptPermissions", false),
            backgroundCallShortcut = store.getFlag("backgroundCallShortcut", true),
            sessionDelegator = store.getFlag("sessionDelegator", true),
            shareScreenWithAgents = store.getFlag("shareScreenWithAgents", false),
            inboxSidebar = store.getFlag("inboxSidebar", true),
            sessionListOptions = store.getFlag("sessionListOptions", true),
            sessionLiveUpdates = store.getFlag("sessionLiveUpdates", true),
            soundEffects = store.getFlag("soundEffects", true),
            openLinksByServerAddress = store.getFlag("openLinksByServerAddress", true),
            sendSound = store.getFlag("sendSound", true),
            recordDiagnostics = store.getFlag("recordDiagnostics", true),
            demoCallAudio = store.getFlag("demoCallAudio", false),
            liveTuning = store.getFlag("liveTuning", false),
            motionMaster = store.getFlag("motionMaster", true),
            performanceHud = store.getFlag("performanceHud", false),
            layoutBounds = store.getFlag("layoutBounds", false),
        )
    )
    val state: StateFlow<UiState> = _state.asStateFlow()

    init {
        DiagnosticsLog.enabled = store.getFlag("recordDiagnostics", true)
        if (store.isPaired()) {
            refreshAll()
            startEvents()
        }
    }

    private fun playToneIfEnabled(kind: String) {
        val s = _state.value
        val allow = when (kind) {
            "send" -> s.soundEffects && s.sendSound
            "demo" -> s.demoCallAudio
            else -> s.soundEffects
        }
        if (!allow || s.soundVolume <= 0.01f) return
        val vol = (s.soundVolume * 100f).toInt().coerceIn(1, 100)
        runCatching {
            val tg = if (toneGenerator != null && lastToneVolume == vol) {
                toneGenerator!!
            } else {
                toneGenerator?.release()
                ToneGenerator(AudioManager.STREAM_NOTIFICATION, vol).also {
                    toneGenerator = it
                    lastToneVolume = vol
                }
            }
            val tone = when (kind) {
                "send" -> ToneGenerator.TONE_PROP_BEEP
                "demo" -> ToneGenerator.TONE_PROP_BEEP2
                else -> ToneGenerator.TONE_PROP_ACK
            }
            tg.startTone(tone, 90)
        }
    }

    override fun onCleared() {
        toneGenerator?.release()
        toneGenerator = null
        super.onCleared()
    }

    private fun maybeNotify(category: String, title: String, body: String) {
        val s = _state.value
        if (!s.notificationsEnabled) return
        val allow = when (s.notifyAbout) {
            "Muted" -> false
            "Approvals & Errors" -> category == "approval" || category == "error"
            "Completions Only" -> category == "completion"
            else -> true
        }
        if (!allow) return
        runCatching {
            val ctx = getApplication<Application>()
            val nm = ctx.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
            val chId = "ditch_companion"
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                nm.createNotificationChannel(
                    NotificationChannel(chId, "Ditch dGPU", NotificationManager.IMPORTANCE_DEFAULT)
                )
            }
            val n = NotificationCompat.Builder(ctx, chId)
                .setSmallIcon(android.R.drawable.stat_notify_chat)
                .setContentTitle(title)
                .setContentText(body)
                .setAutoCancel(true)
                .build()
            nm.notify((System.currentTimeMillis() % Int.MAX_VALUE).toInt(), n)
        }
    }

    fun recordCallEvent(entry: String) {
        val next = (_state.value.callHistory + entry).takeLast(50)
        store.callHistory = next
        _state.update { it.copy(callHistory = next) }
    }

    fun addAttachment(path: String) {
        _state.update { s ->
            if (s.attachments.contains(path)) s else s.copy(attachments = s.attachments + path)
        }
    }

    fun removeAttachment(path: String) {
        _state.update { s -> s.copy(attachments = s.attachments.filterNot { it == path }) }
    }

    fun loadFiles(query: String = "") {
        if (!store.isPaired()) return
        viewModelScope.launch {
            runCatching { client.listFiles(query) }
                .onSuccess { files -> _state.update { it.copy(availableFiles = files) } }
                .onFailure { err -> DiagnosticsLog.record("E", "Files", err.message ?: "failed") }
        }
    }

    fun selectProject(name: String) {
        val prev = _state.value.selectedProject
        store.selectedProject = name
        _state.update { it.copy(selectedProject = name) }
        val projectPath = _state.value.projects.firstOrNull { it.name == name }?.path
        if (store.isPaired() && !projectPath.isNullOrBlank()) {
            viewModelScope.launch {
                runCatching { client.selectProject(projectPath) }
                    .onFailure { err ->
                        store.selectedProject = prev
                        _state.update {
                            it.copy(
                                selectedProject = prev,
                                errorMessage = err.message ?: "Failed to switch project",
                            )
                        }
                    }
            }
        }
    }

    fun selectAgent(agent: String) {
        _state.update { it.copy(selectedAgent = agent) }
        val sid = _state.value.activeSession?.id
        if (store.isPaired() && sid != null) {
            viewModelScope.launch {
                runCatching { client.updateSessionMode(sid, agent.lowercase()) }
                    .onFailure { err -> _state.update { it.copy(errorMessage = err.message) } }
            }
        }
    }

    fun selectModel(model: String) {
        val prev = _state.value.selectedModel
        _state.update { it.copy(selectedModel = model, statusNotice = "Updating model to $model") }
        if (store.isPaired()) {
            viewModelScope.launch {
                runCatching { client.selectModel(model, _state.value.activeSession?.id) }
                    .onSuccess { _state.update { it.copy(statusNotice = "Model set to $model") } }
                    .onFailure { err ->
                        _state.update {
                            it.copy(
                                selectedModel = prev,
                                errorMessage = err.message ?: "Failed to update model",
                            )
                        }
                    }
            }
        }
    }

    fun triggerModelPickerLoad() {
        viewModelScope.launch {
            if (!store.isPaired()) {
                _state.update { it.copy(modelsLoading = false, statusNotice = "Pair a host to load models.") }
                return@launch
            }
            _state.update { it.copy(modelsLoading = true) }
            runCatching { client.listModels() }
                .onSuccess { res ->
                    _state.update {
                        val mergedToggles = res.models.associateWith { id -> it.modelToggles[id] ?: true }
                        store.modelToggles = mergedToggles
                        it.copy(
                            modelsLoading = false,
                            modelsCatalog = res,
                            selectedModel = res.activeModel.ifBlank { it.selectedModel },
                            availableModels = res.models,
                            modelToggles = mergedToggles,
                        )
                    }
                }
                .onFailure { err ->
                    _state.update { it.copy(modelsLoading = false, errorMessage = err.message ?: "Failed loading models") }
                }
        }
    }

    fun loadConnections() {
        viewModelScope.launch {
            _state.update { it.copy(connectionsLoading = true) }
            val list = if (store.isPaired()) {
                val tel = runCatching { client.telemetry() }.getOrNull()
                val online = tel != null
                listOf(
                    ConnectionEntry(
                        id = _state.value.serverId,
                        label = if (store.hostUrl.startsWith("https://")) "Remote Tunnel Host" else "Paired Laptop Host",
                        endpoint = store.hostUrl,
                        kind = if (store.hostUrl.startsWith("https://")) "Remote / opentunnel.xyz" else "Local / LAN",
                        online = online,
                    )
                )
            } else {
                emptyList()
            }
            _state.update {
                it.copy(
                    connectionsLoading = false,
                    connections = list,
                    connectionState = if (list.any { c -> c.online }) ServerConnectionState.Online else if (store.isPaired()) ServerConnectionState.Reconnecting else ServerConnectionState.Offline,
                )
            }
        }
    }

    fun setThemeMode(mode: ThemeMode) {
        store.themeMode = mode
        _state.update { it.copy(themeMode = mode) }
    }

    fun setSyntaxTheme(id: String) {
        store.syntaxThemeId = id
        _state.update { it.copy(syntaxThemeId = id) }
    }

    fun setLanguage(code: String) {
        store.languageCode = code
        _state.update { it.copy(languageCode = code) }
    }

    fun setVerbosity(level: VerbosityLevel) {
        store.verbosity = level
        _state.update { it.copy(verbosity = level) }
    }

    fun setGroupBy(value: String) {
        store.groupBy = value
        _state.update { it.copy(groupBy = value) }
    }

    fun setModelFilterMode(mode: ModelFilterMode) {
        store.modelFilterMode = mode
        _state.update { it.copy(modelFilterMode = mode) }
    }

    fun toggleModelVisibility(model: String) {
        _state.update { cur ->
            val next = cur.modelToggles.toMutableMap()
            next[model] = !(next[model] ?: true)
            store.modelToggles = next
            cur.copy(modelToggles = next)
        }
    }

    fun showEveryModel() {
        _state.update { cur ->
            val next = cur.availableModels.associateWith { true }
            store.modelToggles = next
            cur.copy(modelToggles = next)
        }
    }

    fun setNotifyAbout(value: String) {
        store.notifyAbout = value
        _state.update { it.copy(notifyAbout = value) }
    }

    fun setSoundVolume(value: Float) {
        store.soundVolume = value
        _state.update { it.copy(soundVolume = value) }
    }

    fun setSlowMotion(scale: SlowMotionScale) {
        store.slowMotion = scale
        _state.update { it.copy(slowMotion = scale) }
    }

    fun updateToggle(key: String, value: Boolean) {
        store.setFlag(key, value)
        _state.update { s ->
            when (key) {
                "returnKeySends" -> { store.returnKeySends = value; s.copy(returnKeySends = value) }
                "agentSelection" -> { store.agentSelection = value; s.copy(agentSelection = value) }
                "dictation" -> { store.dictation = value; s.copy(dictation = value) }
                "showThinking" -> { store.showThinking = value; s.copy(showThinking = value) }
                "openSessionsPinned" -> { store.openSessionsPinned = value; s.copy(openSessionsPinned = value) }
                "enableVoice" -> { store.enableVoice = value; s.copy(enableVoice = value) }
                "notificationsEnabled" -> { store.notificationsEnabled = value; s.copy(notificationsEnabled = value) }
                "showTokenSpeed" -> { store.showTokenSpeed = value; s.copy(showTokenSpeed = value) }
                "hideUnusedModels" -> s.copy(hideUnusedModels = value)
                "autoAcceptPermissions" -> {
                    if (store.isPaired()) {
                        viewModelScope.launch {
                            runCatching {
                                client.updateConfig(JSONObject().put("auto_accept_permissions", value))
                            }.onFailure { err ->
                                store.setFlag(key, !value)
                                _state.update { cur ->
                                    cur.copy(
                                        autoAcceptPermissions = !value,
                                        errorMessage = err.message ?: "Failed to update auto-accept setting",
                                    )
                                }
                            }
                        }
                    }
                    s.copy(autoAcceptPermissions = value)
                }
                "backgroundCallShortcut" -> s.copy(backgroundCallShortcut = value)
                "sessionDelegator" -> s.copy(sessionDelegator = value)
                "shareScreenWithAgents" -> s.copy(shareScreenWithAgents = value)
                "inboxSidebar" -> s.copy(inboxSidebar = value)
                "sessionListOptions" -> s.copy(sessionListOptions = value)
                "sessionLiveUpdates" -> s.copy(sessionLiveUpdates = value)
                "soundEffects" -> s.copy(soundEffects = value)
                "openLinksByServerAddress" -> s.copy(openLinksByServerAddress = value)
                "previewLinksInApp" -> s.copy(previewLinksInApp = value)
                "sendSound" -> s.copy(sendSound = value)
                "recordDiagnostics" -> {
                    DiagnosticsLog.enabled = value
                    s.copy(recordDiagnostics = value)
                }
                "demoCallAudio" -> {
                    if (value) playToneIfEnabled("demo")
                    s.copy(demoCallAudio = value)
                }
                "liveTuning" -> s.copy(liveTuning = value)
                "motionMaster" -> s.copy(motionMaster = value)
                "performanceHud" -> s.copy(performanceHud = value)
                "layoutBounds" -> s.copy(layoutBounds = value)
                else -> s
            }
        }
    }

    fun pair(url: String, code: String, deviceName: String) {
        viewModelScope.launch {
            _state.update { it.copy(isLoading = true, errorMessage = null, connectionState = ServerConnectionState.Reconnecting) }
            runCatching {
                val (deviceId, token) = client.pairComplete(url, code, deviceName)
                store.hostUrl = url
                store.deviceId = deviceId
                store.token = token
            }.onSuccess {
                val sid = deriveServerId(store.hostUrl, store.deviceId)
                val entry = ConnectionEntry(
                    id = sid,
                    label = if (store.hostUrl.startsWith("https://")) "Remote Tunnel Host" else "Paired Laptop Host",
                    endpoint = store.hostUrl,
                    kind = if (store.hostUrl.startsWith("https://")) "Remote / opentunnel.xyz" else "Local / LAN",
                    online = true,
                )
                _state.update {
                    it.copy(
                        serverId = sid,
                        isPaired = true,
                        hostUrl = store.hostUrl,
                        connectionState = ServerConnectionState.Online,
                        connections = listOf(entry),
                        isLoading = false,
                        statusNotice = "Paired with host",
                    )
                }
                refreshAll()
                startEvents()
            }.onFailure { err ->
                _state.update {
                    it.copy(isLoading = false, connectionState = ServerConnectionState.Offline, errorMessage = err.message ?: "Pairing failed")
                }
            }
        }
    }

    fun disconnect() {
        wsJob?.cancel()
        store.clearPairing()
        _state.update {
            it.copy(
                serverId = AppDefaults.defaultServerId,
                isPaired = false,
                connectionState = ServerConnectionState.Offline,
                connections = emptyList(),
                hostUrl = store.hostUrl,
                activeSession = null,
            )
        }
    }

    fun clearError() {
        _state.update { it.copy(errorMessage = null) }
    }

    fun newSession() {
        _state.update {
            it.copy(
                activeSession = null,
                streamingText = "",
                streamingReasoning = "",
                liveTools = emptyList(),
                errorMessage = null,
            )
        }
    }

    fun deleteSession(session: DitchSession) {
        viewModelScope.launch {
            if (store.isPaired()) {
                val res = runCatching { client.deleteSession(session.id) }
                if (res.isFailure) {
                    _state.update {
                        it.copy(errorMessage = res.exceptionOrNull()?.message ?: "Failed to delete session")
                    }
                    return@launch
                }
            }
            val nextPinned = _state.value.openSessionIds - session.id
            store.openSessionIds = nextPinned
            _state.update { cur ->
                val remaining = cur.sessions.filterNot { it.id == session.id }
                val deletingActive = cur.activeSession?.id == session.id
                cur.copy(
                    sessions = remaining,
                    openSessionIds = nextPinned,
                    activeSession = if (deletingActive) null else cur.activeSession,
                    isBusy = if (deletingActive) false else cur.isBusy,
                    streamingText = if (deletingActive) "" else cur.streamingText,
                    streamingReasoning = if (deletingActive) "" else cur.streamingReasoning,
                    liveTools = if (deletingActive) emptyList() else cur.liveTools,
                    statusNotice = "Session deleted",
                )
            }
        }
    }

    fun selectSession(session: DitchSession) {
        val nextPinned = _state.value.openSessionIds + session.id
        store.openSessionIds = nextPinned
        _state.update {
            it.copy(
                activeSession = session,
                openSessionIds = nextPinned,
                selectedProject = session.project,
                selectedAgent = session.agentMode.replaceFirstChar(Char::uppercase),
                streamingText = "",
                streamingReasoning = "",
                liveTools = emptyList(),
            )
        }
        if (store.isPaired()) {
            viewModelScope.launch {
                runCatching { client.getSession(session.id) }
                    .onSuccess { remote -> _state.update { it.copy(activeSession = remote) } }
            }
        }
    }

    fun sendMessage(text: String) {
        val prompt = text.trim()
        if (prompt.isEmpty()) return
        if (!store.isPaired()) {
            _state.update {
                it.copy(errorMessage = "Pair your laptop host in Settings > Connections before sending messages.")
            }
            return
        }
        val attachments = _state.value.attachments
        playToneIfEnabled("send")
        viewModelScope.launch {
            runCatching {
                val sid = _state.value.activeSession?.id ?: client.createSession(_state.value.selectedAgent.lowercase()).id
                _state.update {
                    it.copy(
                        isBusy = true,
                        errorMessage = null,
                        streamingText = "",
                        streamingReasoning = "",
                        liveTools = emptyList(),
                        attachments = emptyList(),
                    )
                }
                client.sendMessage(sid, prompt, _state.value.selectedAgent.lowercase(), attachments)
                val updated = client.getSession(sid)
                val nextPinned = _state.value.openSessionIds + sid
                store.openSessionIds = nextPinned
                _state.update {
                    it.copy(
                        activeSession = updated,
                        openSessionIds = nextPinned,
                        sessions = listOf(updated) + it.sessions.filterNot { s -> s.id == updated.id },
                    )
                }
            }.onFailure { err ->
                _state.update { it.copy(isBusy = false, errorMessage = err.message ?: "Failed to send") }
                maybeNotify("error", "Send failed", err.message ?: "Could not reach host")
            }
        }
    }

    fun stopGeneration() {
        val sid = _state.value.activeSession?.id ?: return
        viewModelScope.launch {
            runCatching { client.abortSession(sid) }
                .onFailure { err ->
                    _state.update { it.copy(errorMessage = err.message ?: "Failed to stop generation") }
                }
            _state.update { it.copy(isBusy = false) }
        }
    }

    fun refreshAll() {
        if (!store.isPaired()) return
        viewModelScope.launch {
            _state.update { it.copy(isLoading = true, errorMessage = null) }
            runCatching {
                val sessions = client.listSessions()
                val approvals = client.pendingApprovals()
                val projects = runCatching { client.listProjects() }.getOrDefault(emptyList())
                val tel = runCatching { client.telemetry() }.getOrNull()
                Triple(sessions, approvals, projects to tel)
            }.onSuccess { (sessions, approvals, extra) ->
                val (projects, tel) = extra
                _state.update {
                    it.copy(
                        isLoading = false,
                        connectionState = ServerConnectionState.Online,
                        sessions = sessions,
                        pendingApprovals = approvals,
                        projects = projects,
                        telemetry = tel ?: it.telemetry,
                    )
                }
            }.onFailure { err ->
                _state.update {
                    it.copy(isLoading = false, connectionState = ServerConnectionState.Reconnecting, errorMessage = err.message)
                }
            }
        }
    }

    fun decideApproval(item: PendingApprovalItem, approved: Boolean) {
        viewModelScope.launch {
            runCatching { client.decideApproval(item.id, approved, item.argsSha256) }
                .onSuccess {
                    _state.update {
                        it.copy(pendingApprovals = it.pendingApprovals.filterNot { a -> a.id == item.id })
                    }
                }
                .onFailure { err -> _state.update { it.copy(errorMessage = err.message) } }
        }
    }

    private fun startEvents() {
        wsJob?.cancel()
        wsJob = viewModelScope.launch {
            client.events().collect { ev ->
                val aid = _state.value.activeSession?.id
                when (ev) {
                    HostEvent.Ready -> _state.update { it.copy(connectionState = ServerConnectionState.Online) }
                    is HostEvent.MessageDelta -> if (ev.sessionId == aid) {
                        _state.update { it.copy(isBusy = true, streamingText = it.streamingText + ev.delta) }
                    }
                    is HostEvent.ReasoningDelta -> if (ev.sessionId == aid) {
                        _state.update { it.copy(isBusy = true, streamingReasoning = it.streamingReasoning + ev.delta) }
                    }
                    is HostEvent.ToolUpdated -> if (ev.sessionId == aid) {
                        _state.update { cur ->
                            val updated = cur.liveTools.toMutableList()
                            val idx = updated.indexOfFirst { it.toolId == ev.toolCallId }
                            val item = DitchMessagePart(
                                kind = "tool_call",
                                toolId = ev.toolCallId,
                                toolName = ev.name,
                                status = ev.status,
                                output = ev.output,
                                diff = ev.diff,
                            )
                            if (idx >= 0) updated[idx] = item else updated.add(item)
                            cur.copy(liveTools = updated)
                        }
                    }
                    is HostEvent.MessageCompleted -> if (ev.sessionId == aid) {
                        _state.update { it.copy(isBusy = false, streamingText = "", streamingReasoning = "", liveTools = emptyList()) }
                        playToneIfEnabled("complete")
                        maybeNotify("completion", "Response complete", _state.value.activeSession?.title ?: "Ditch dGPU")
                        runCatching { client.getSession(ev.sessionId) }
                            .onSuccess { s ->
                                _state.update {
                                    it.copy(
                                        activeSession = s,
                                        sessions = it.sessions.map { existing -> if (existing.id == s.id) s else existing },
                                    )
                                }
                            }
                    }
                    is HostEvent.SessionDeleted -> {
                        val nextPinned = _state.value.openSessionIds - ev.sessionId
                        store.openSessionIds = nextPinned
                        _state.update { cur ->
                            val deletingActive = cur.activeSession?.id == ev.sessionId
                            cur.copy(
                                sessions = cur.sessions.filterNot { it.id == ev.sessionId },
                                openSessionIds = nextPinned,
                                activeSession = if (deletingActive) null else cur.activeSession,
                                isBusy = if (deletingActive) false else cur.isBusy,
                                streamingText = if (deletingActive) "" else cur.streamingText,
                                streamingReasoning = if (deletingActive) "" else cur.streamingReasoning,
                                liveTools = if (deletingActive) emptyList() else cur.liveTools,
                            )
                        }
                    }
                    is HostEvent.ApprovalRequested -> {
                        maybeNotify("approval", "Approval required", ev.approval.summary)
                        _state.update { cur ->
                            if (cur.pendingApprovals.any { it.id == ev.approval.id }) cur
                            else cur.copy(pendingApprovals = cur.pendingApprovals + ev.approval)
                        }
                    }
                    is HostEvent.ApprovalResolved -> {
                        _state.update { it.copy(pendingApprovals = it.pendingApprovals.filterNot { a -> a.id == ev.approvalId }) }
                    }
                    is HostEvent.Error -> {
                        maybeNotify("error", "Host error", ev.message)
                        _state.update { it.copy(isBusy = false, connectionState = ServerConnectionState.Reconnecting, errorMessage = ev.message) }
                    }
                }
            }
        }
    }
}
