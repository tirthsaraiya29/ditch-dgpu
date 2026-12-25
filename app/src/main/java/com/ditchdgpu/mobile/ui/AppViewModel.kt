package com.ditchdgpu.mobile.ui

import android.app.Application
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.ditchdgpu.mobile.data.*
import com.ditchdgpu.mobile.ui.theme.ThemeMode
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

data class UiState(
    val serverId: String = SampleData.defaultServerId,
    val endpointHint: String = SampleData.defaultEndpointHint,
    val hostUrl: String = "",
    val isPaired: Boolean = false,
    val connectionState: ServerConnectionState = ServerConnectionState.Reconnecting,
    val isLoading: Boolean = false,
    val isBusy: Boolean = false,
    // Appearance & locale
    val themeMode: ThemeMode = ThemeMode.Dark,
    val syntaxThemeId: String = "opencode",
    val languageCode: String = "system",
    // Workspace
    val projects: List<ProjectItem> = emptyList(),
    val selectedProject: String = "",
    val sessions: List<DitchSession> = emptyList(),
    val activeSession: DitchSession? = null,
    val selectedAgent: String = "Build",
    val selectedModel: String = SampleData.models.first(),
    val availableModels: List<String> = SampleData.models,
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
    val modelToggles: Map<String, Boolean> = SampleData.models.associateWith { true },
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

    private val _state = MutableStateFlow(
        UiState(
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
        if (store.isPaired()) {
            refreshAll()
            startEvents()
        }
    }

    fun selectProject(name: String) {
        store.selectedProject = name
        _state.update { it.copy(selectedProject = name) }
    }

    fun selectAgent(agent: String) {
        _state.update { it.copy(selectedAgent = agent) }
    }

    fun selectModel(model: String) {
        _state.update { it.copy(selectedModel = model, statusNotice = "Model set to $model") }
        if (store.isPaired()) {
            viewModelScope.launch {
                runCatching { client.selectModel(model, _state.value.activeSession?.id) }
            }
        }
    }

    fun triggerModelPickerLoad() {
        viewModelScope.launch {
            _state.update { it.copy(modelsLoading = true) }
            if (store.isPaired()) {
                val res = runCatching { client.listModels() }.getOrNull()
                if (res != null && res.models.isNotEmpty()) {
                    _state.update {
                        it.copy(
                            modelsLoading = false,
                            modelsCatalog = res,
                            availableModels = res.models,
                            modelToggles = res.models.associateWith { id -> it.modelToggles[id] ?: true },
                        )
                    }
                    return@launch
                }
            }
            delay(350)
            _state.update { it.copy(modelsLoading = false) }
        }
    }

    fun loadConnections() {
        viewModelScope.launch {
            _state.update { it.copy(connectionsLoading = true) }
            delay(450)
            val list = if (store.isPaired()) {
                listOf(
                    ConnectionEntry(
                        id = _state.value.serverId,
                        label = if (store.hostUrl.startsWith("https://")) "Remote Tunnel Host" else "Paired Laptop Host",
                        endpoint = store.hostUrl,
                        kind = if (store.hostUrl.startsWith("https://")) "Remote / opentunnel.xyz" else "Local / LAN",
                        online = _state.value.connectionState == ServerConnectionState.Online,
                    )
                )
            } else {
                emptyList()
            }
            _state.update { it.copy(connectionsLoading = false, connections = list) }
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
            cur.copy(modelToggles = next)
        }
    }

    fun showEveryModel() {
        _state.update { cur ->
            cur.copy(modelToggles = cur.availableModels.associateWith { true })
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
                "autoAcceptPermissions" -> s.copy(autoAcceptPermissions = value)
                "backgroundCallShortcut" -> s.copy(backgroundCallShortcut = value)
                "sessionDelegator" -> s.copy(sessionDelegator = value)
                "shareScreenWithAgents" -> s.copy(shareScreenWithAgents = value)
                "inboxSidebar" -> s.copy(inboxSidebar = value)
                "sessionListOptions" -> s.copy(sessionListOptions = value)
                "sessionLiveUpdates" -> s.copy(sessionLiveUpdates = value)
                "soundEffects" -> s.copy(soundEffects = value)
                "openLinksByServerAddress" -> s.copy(openLinksByServerAddress = value)
                "sendSound" -> s.copy(sendSound = value)
                "recordDiagnostics" -> s.copy(recordDiagnostics = value)
                "demoCallAudio" -> s.copy(demoCallAudio = value)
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
                val entry = ConnectionEntry(
                    id = _state.value.serverId,
                    label = if (store.hostUrl.startsWith("https://")) "Remote Tunnel Host" else "Paired Laptop Host",
                    endpoint = store.hostUrl,
                    kind = if (store.hostUrl.startsWith("https://")) "Remote / opentunnel.xyz" else "Local / LAN",
                    online = true,
                )
                _state.update {
                    it.copy(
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

    fun selectSession(session: DitchSession) {
        _state.update {
            it.copy(
                activeSession = session,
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
        val userMsg = DitchMessage(
            id = "local-${System.currentTimeMillis()}",
            role = "user",
            content = prompt,
            parts = listOf(DitchMessagePart(kind = "text", text = prompt)),
        )
        if (!store.isPaired()) {
            val cur = _state.value.activeSession ?: DitchSession(
                id = "draft-${System.currentTimeMillis()}",
                title = prompt.take(40),
                agentMode = _state.value.selectedAgent.lowercase(),
                model = _state.value.selectedModel,
                messages = emptyList(),
                project = _state.value.selectedProject,
                preview = prompt,
                relativeTime = "now",
            )
            val reply = DitchMessage(
                id = "reply-${System.currentTimeMillis()}",
                role = "assistant",
                content = "Offline preview mode: pair your laptop host in Settings > Connections to stream live responses.",
                parts = listOf(
                    DitchMessagePart(
                        kind = "text",
                        text = "Offline preview mode: pair your laptop host in Settings > Connections to stream live responses.",
                    )
                ),
                model = _state.value.selectedModel,
            )
            val updated = cur.copy(messages = cur.messages + userMsg + reply, preview = prompt, relativeTime = "now")
            _state.update {
                it.copy(
                    activeSession = updated,
                    sessions = listOf(updated) + it.sessions.filterNot { s -> s.id == updated.id },
                )
            }
            return
        }
        viewModelScope.launch {
            runCatching {
                val sid = _state.value.activeSession?.id ?: client.createSession(_state.value.selectedAgent.lowercase()).id
                _state.update { it.copy(isBusy = true, errorMessage = null, streamingText = "", liveTools = emptyList()) }
                client.sendMessage(sid, prompt, _state.value.selectedAgent.lowercase())
                val updated = client.getSession(sid)
                _state.update { it.copy(activeSession = updated) }
            }.onFailure { err ->
                _state.update { it.copy(isBusy = false, errorMessage = err.message ?: "Failed to send") }
            }
        }
    }

    fun stopGeneration() {
        val sid = _state.value.activeSession?.id ?: return
        viewModelScope.launch {
            val _ignored = runCatching { client.abortSession(sid) }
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
                sessions to approvals
            }.onSuccess { (sessions, approvals) ->
                _state.update {
                    it.copy(
                        isLoading = false,
                        connectionState = ServerConnectionState.Online,
                        sessions = if (sessions.isNotEmpty()) sessions else it.sessions,
                        pendingApprovals = approvals,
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
                        runCatching { client.getSession(ev.sessionId) }
                            .onSuccess { s -> _state.update { it.copy(activeSession = s) } }
                    }
                    is HostEvent.ApprovalRequested -> {
                        _state.update { it.copy(pendingApprovals = it.pendingApprovals + ev.approval) }
                    }
                    is HostEvent.ApprovalResolved -> {
                        _state.update { it.copy(pendingApprovals = it.pendingApprovals.filterNot { a -> a.id == ev.approvalId }) }
                    }
                    is HostEvent.Error -> {
                        _state.update { it.copy(isBusy = false, connectionState = ServerConnectionState.Reconnecting, errorMessage = ev.message) }
                    }
                }
            }
        }
    }
}
