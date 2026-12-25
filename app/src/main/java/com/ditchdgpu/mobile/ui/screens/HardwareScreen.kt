package com.ditchdgpu.mobile.ui.screens
import androidx.compose.runtime.Composable
@Composable
fun HardwareScreen() {
    ScreenColumn {
        Eyebrow("HOST / RESOURCE TELEMETRY")
        ScreenTitle("Hardware", "Resource visibility for the thin-laptop inference environment.")
        EmptyState("Telemetry unavailable",
            "No host telemetry collector or API exists in the inspected repository. CPU, memory, GPU, temperature and throughput values are deliberately not fabricated.")
        Eyebrow("LIVE METRICS · BACKEND REQUIRED")
    }
}
