package com.ditchdgpu.mobile.ui.screens
import androidx.compose.runtime.Composable
import com.ditchdgpu.mobile.BuildConfig
@Composable
fun SettingsScreen() {
    ScreenColumn {
        Eyebrow("CLIENT / CONFIGURATION")
        ScreenTitle("Settings", "Application information and connection controls.")
        DataRow("APPLICATION", "Ditch dGPU for Android")
        DataRow("VERSION", BuildConfig.VERSION_NAME)
        DataRow("APPEARANCE", "Dark · fixed")
        DataRow("HOST CONNECTION", "Not configured")
        DataRow("SECURE PAIRING", "Not implemented")
        EmptyState("Host settings are not available",
            "Connection, credential, biometric and inference preferences will be added after the host protocol and trust model are defined.")
        Eyebrow("CLIENT FOUNDATION · IN PROGRESS")
    }
}
