package com.ditchdgpu.mobile.data

data class DitchMessagePart(
    val kind: String,
    val text: String = "",
    val toolId: String = "",
    val toolName: String = "",
    val status: String = "",
    val output: String? = null,
    val diff: String? = null,
    val durationMs: Long? = null,
)

data class DitchMessage(
    val id: String,
    val role: String,
    val content: String,
    val parts: List<DitchMessagePart>,
    val model: String? = null,
    val tokensPerSec: Double? = null,
)

data class DitchSession(
    val id: String,
    val title: String,
    val agentMode: String,
    val model: String?,
    val messages: List<DitchMessage>,
)

data class PendingApprovalItem(
    val id: String,
    val sessionId: String,
    val toolName: String,
    val summary: String,
    val argsJson: String,
    val argsSha256: String,
    val diffPreview: String?,
    val expiresAtUnixMs: Long,
)

data class ModelCatalog(
    val activeModel: String,
    val endpoint: String,
    val models: List<String>,
    val error: String?,
)

data class HostTelemetry(
    val cpuUsagePercent: Double?,
    val cpuCores: Int,
    val memoryUsedMib: Long,
    val memoryTotalMib: Long,
    val batteryPercent: Int?,
    val onAcPower: Boolean?,
    val maxTempCelsius: Double?,
    val inferenceEndpoint: String,
    val inferenceReachable: Boolean,
    val activeModel: String?,
)

sealed interface HostEvent {
    data object Ready : HostEvent
    data class MessageDelta(val sessionId: String, val delta: String) : HostEvent
    data class ReasoningDelta(val sessionId: String, val delta: String) : HostEvent
    data class ToolUpdated(
        val sessionId: String,
        val toolCallId: String,
        val name: String,
        val status: String,
        val output: String?,
        val diff: String?,
    ) : HostEvent
    data class MessageCompleted(val sessionId: String) : HostEvent
    data class ApprovalRequested(val approval: PendingApprovalItem) : HostEvent
    data class ApprovalResolved(val approvalId: String) : HostEvent
    data class Error(val sessionId: String?, val message: String) : HostEvent
}
