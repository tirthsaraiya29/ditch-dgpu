package com.ditchdgpu.mobile.ui

import android.app.Application
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.ditchdgpu.mobile.data.*
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

data class UiState(
    val hostUrl: String = "",
    val isPaired: Boolean = false,
    val isConnected: Boolean = false,
    val isLoading: Boolean = false,
    val isBusy: Boolean = false,
    val darkTheme: Boolean = true,
    val showTokenSpeed: Boolean = true,
    val sessions: List<DitchSession> = emptyList(),
    val activeSession: DitchSession? = null,
    val agentMode: String = "build",
    val streamingText: String = "",
    val streamingReasoning: String = "",
    val liveTools: List<DitchMessagePart> = emptyList(),
    val models: ModelCatalog? = null,
    val telemetry: HostTelemetry? = null,
    val pendingApprovals: List<PendingApprovalItem> = emptyList(),
    val errorMessage: String? = null,
    val statusNotice: String? = null,
)

class AppViewModel(application: Application) : AndroidViewModel(application) {
    val store = HostStore(application)
    private val client = DitchApiClient({ store.hostUrl }, { store.token })
    private var wsJob: Job? = null

    private val _state = MutableStateFlow(
        UiState(
            hostUrl = store.hostUrl,
            isPaired = store.isPaired(),
            darkTheme = store.darkTheme,
            showTokenSpeed = store.showTokenSpeed,
        )
    )
    val state: StateFlow<UiState> = _state.asStateFlow()

    init {
        if (store.isPaired()) {
            refreshAll()
            startEvents()
        }
    }

    fun pair(url: String, code: String, deviceName: String) {
        viewModelScope.launch {
            _state.update { it.copy(isLoading = true, errorMessage = null, statusNotice = null) }
            runCatching {
                val (deviceId, token) = client.pairComplete(url, code, deviceName)
                store.hostUrl = url
                store.deviceId = deviceId
                store.token = token
            }.onSuccess {
                _state.update { it.copy(isPaired = true, hostUrl = store.hostUrl, isLoading = false, statusNotice = "Paired with host") }
                refreshAll()
                startEvents()
            }.onFailure { err ->
                _state.update { it.copy(isLoading = false, errorMessage = err.message ?: "Pairing failed") }
            }
        }
    }

    fun disconnect() {
        wsJob?.cancel()
        store.clearPairing()
        _state.update {
            UiState(hostUrl = store.hostUrl, darkTheme = store.darkTheme, showTokenSpeed = store.showTokenSpeed)
        }
    }

    fun toggleTheme() {
        val next = !_state.value.darkTheme
        store.darkTheme = next
        _state.update { it.copy(darkTheme = next) }
    }

    fun toggleTokenSpeed() {
        val next = !_state.value.showTokenSpeed
        store.showTokenSpeed = next
        _state.update { it.copy(showTokenSpeed = next) }
    }

    fun clearError() {
        _state.update { it.copy(errorMessage = null) }
    }

    fun refreshAll() {
        if (!store.isPaired()) return
        viewModelScope.launch {
            _state.update { it.copy(isLoading = true, errorMessage = null) }
            runCatching {
                val sessions = client.listSessions()
                val approvals = client.pendingApprovals()
                val active = _state.value.activeSession?.id?.let { id -> sessions.find { it.id == id } } ?: sessions.firstOrNull()
                Triple(sessions, active, approvals)
            }.onSuccess { (sessions, active, approvals) ->
                _state.update {
                    it.copy(
                        isLoading = false,
                        isConnected = true,
                        sessions = sessions,
                        activeSession = active,
                        agentMode = active?.agentMode ?: it.agentMode,
                        pendingApprovals = approvals,
                    )
                }
            }.onFailure { err ->
                _state.update { it.copy(isLoading = false, isConnected = false, errorMessage = err.message ?: "Host unreachable") }
            }
        }
    }

    fun refreshModels() {
        if (!store.isPaired()) return
        viewModelScope.launch {
            runCatching { client.listModels() }
                .onSuccess { catalog -> _state.update { it.copy(models = catalog) } }
                .onFailure { err -> _state.update { it.copy(errorMessage = err.message) } }
        }
    }

    fun refreshTelemetry() {
        if (!store.isPaired()) return
        viewModelScope.launch {
            runCatching { client.telemetry() }
                .onSuccess { snap -> _state.update { it.copy(telemetry = snap) } }
                .onFailure { err -> _state.update { it.copy(errorMessage = err.message) } }
        }
    }

    fun selectSession(id: String) {
        viewModelScope.launch {
            runCatching { client.getSession(id) }
                .onSuccess { s ->
                    _state.update {
                        it.copy(
                            activeSession = s,
                            agentMode = s.agentMode,
                            streamingText = "",
                            streamingReasoning = "",
                            liveTools = emptyList(),
                        )
                    }
                }
                .onFailure { err -> _state.update { it.copy(errorMessage = err.message) } }
        }
    }

    fun createSession() {
        viewModelScope.launch {
            runCatching { client.createSession(_state.value.agentMode) }
                .onSuccess { s ->
                    _state.update {
                        it.copy(
                            sessions = listOf(s) + it.sessions,
                            activeSession = s,
                            streamingText = "",
                            streamingReasoning = "",
                            liveTools = emptyList(),
                        )
                    }
                }
                .onFailure { err -> _state.update { it.copy(errorMessage = err.message) } }
        }
    }

    fun deleteSession(id: String) {
        viewModelScope.launch {
            runCatching { client.deleteSession(id) }
                .onSuccess { refreshAll() }
                .onFailure { err -> _state.update { it.copy(errorMessage = err.message) } }
        }
    }

    fun toggleMode() {
        val next = if (_state.value.agentMode == "build") "plan" else "build"
        _state.update { it.copy(agentMode = next) }
        _state.value.activeSession?.id?.let { sid ->
            viewModelScope.launch { runCatching { client.updateSessionMode(sid, next) } }
        }
    }

    fun selectModel(model: String) {
        viewModelScope.launch {
            runCatching { client.selectModel(model, _state.value.activeSession?.id) }
                .onSuccess {
                    _state.update { it.copy(statusNotice = "Model set to $model") }
                    refreshModels()
                }
                .onFailure { err -> _state.update { it.copy(errorMessage = err.message) } }
        }
    }

    fun sendMessage(text: String) {
        val prompt = text.trim()
        if (prompt.isEmpty() || !store.isPaired()) return
        viewModelScope.launch {
            runCatching {
                val sid = _state.value.activeSession?.id ?: client.createSession(_state.value.agentMode).id
                _state.update { it.copy(isBusy = true, errorMessage = null, streamingText = "", liveTools = emptyList()) }
                client.sendMessage(sid, prompt, _state.value.agentMode)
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
            runCatching { client.abortSession(sid) }
            _state.update { it.copy(isBusy = false) }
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
                    HostEvent.Ready -> _state.update { it.copy(isConnected = true) }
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
                        selectSession(ev.sessionId)
                    }
                    is HostEvent.ApprovalRequested -> {
                        _state.update { it.copy(pendingApprovals = it.pendingApprovals + ev.approval) }
                    }
                    is HostEvent.ApprovalResolved -> {
                        _state.update { it.copy(pendingApprovals = it.pendingApprovals.filterNot { a -> a.id == ev.approvalId }) }
                    }
                    is HostEvent.Error -> {
                        _state.update { it.copy(isBusy = false, errorMessage = ev.message) }
                    }
                }
            }
        }
    }
}
