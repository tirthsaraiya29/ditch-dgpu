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
    val project: String = "capstone",
    val preview: String = "",
    val relativeTime: String = "now",
)

data class ProjectItem(
    val id: String,
    val name: String,
    val path: String,
    val branch: String = "main",
)

enum class ServerConnectionState {
    Online,
    Reconnecting,
    Offline,
}

enum class VerbosityLevel(val label: String, val helper: String) {
    Low("Low", "Tool calls fold into one line."),
    Medium("Medium", "Tool calls show summary and status."),
    High("High", "Tool calls expand with full output and diffs."),
}

enum class ModelFilterMode(val label: String, val helper: String) {
    Hide("Hide", "Turn off the models you don't use."),
    OnlyShow("Only Show", "Turn on just the models you use."),
}

enum class SlowMotionScale(val label: String, val factor: Float) {
    Normal("1×", 1f),
    Half("0.5×", 0.5f),
    Quarter("0.25×", 0.25f),
    Tenth("0.1×", 0.1f),
}

data class LanguageOption(
    val code: String,
    val name: String,
    val nativeName: String,
    val suggested: Boolean = false,
)

data class ChangelogEntry(
    val date: String,
    val title: String,
    val description: String,
    val badgeColorHex: Long,
    val iconKey: String,
)

data class ConnectionEntry(
    val id: String,
    val label: String,
    val endpoint: String,
    val kind: String,
    val online: Boolean,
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

object SampleData {
    val defaultServerId = "unpaired"
    val defaultEndpointHint = "Not paired"

    val projects: List<ProjectItem> = emptyList()

    val sessions: List<DitchSession> = emptyList()

    val models = listOf(
        "qwen3-coder-30b",
        "deepseek-r1-14b",
        "llama-3.3-8b-local",
        "gemma-3-12b-it",
        "mistral-small-24b",
        "phi-4-mini",
    )

    val agents = listOf("Build", "Plan", "Review")

    val languages = listOf(
        LanguageOption("system", "System Default", "English (United States)"),
        LanguageOption("en", "English", "English", suggested = true),
        LanguageOption("ar", "Arabic", "العربية"),
        LanguageOption("de", "German", "Deutsch"),
        LanguageOption("es", "Spanish", "Español"),
        LanguageOption("fr", "French", "Français"),
        LanguageOption("hi", "Hindi", "हिन्दी"),
        LanguageOption("it", "Italian", "Italiano"),
        LanguageOption("ja", "Japanese", "日本語"),
        LanguageOption("ko", "Korean", "한국어"),
        LanguageOption("pt", "Portuguese", "Português"),
        LanguageOption("zh", "Chinese (Simplified)", "简体中文"),
    )

    val changelog = listOf(
        ChangelogEntry(
            date = "7 November",
            title = "Live Theme Preview",
            description = "Switch between Ditch dGPU, Everforest, Flexoki, GitHub, VS Code, Witch Hazel, and Zenburn with instant preview.",
            badgeColorHex = 0xFF6366F1,
            iconKey = "palette",
        ),
        ChangelogEntry(
            date = "6 November",
            title = "Animated Connection Waveform",
            description = "Monitor online, reconnecting, and offline host states directly from the Settings hub.",
            badgeColorHex = 0xFF22C55E,
            iconKey = "wave",
        ),
        ChangelogEntry(
            date = "5 November",
            title = "Model Visibility Filters",
            description = "Hide unused models or switch to Only Show mode to keep the composer picker focused.",
            badgeColorHex = 0xFF3B82F6,
            iconKey = "models",
        ),
        ChangelogEntry(
            date = "4 November",
            title = "Session Drawer Redesign",
            description = "Quickly scan project subtitles, message previews, and relative timestamps with a sticky footer.",
            badgeColorHex = 0xFFF59E0B,
            iconKey = "inbox",
        ),
        ChangelogEntry(
            date = "3 November",
            title = "Developer Layout Bounds",
            description = "Outline UI bounds and highlight interactive touch targets under 48dp in red.",
            badgeColorHex = 0xFFEF4444,
            iconKey = "dev",
        ),
    )
}
