package com.ditchdgpu.mobile.ui.screens
import androidx.compose.runtime.Composable
@Composable
fun SessionsScreen() {
    ScreenColumn {
        Eyebrow("WORKSPACE / HISTORY")
        ScreenTitle("Sessions", "Conversation and task history from a connected Ditch dGPU host.")
        EmptyState("Session history unavailable",
            "There is no implemented agent persistence layer or session API in the repository yet. No sample sessions are shown.")
        Eyebrow("SOURCE STATUS · BACKEND REQUIRED")
    }
}
