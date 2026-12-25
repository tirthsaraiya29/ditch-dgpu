package com.ditchdgpu.mobile.ui.screens
import androidx.compose.runtime.Composable
@Composable
fun ModelsScreen() {
    ScreenColumn {
        Eyebrow("INFERENCE / MODEL CATALOG")
        ScreenTitle("Models", "Inspect and select models available on the connected laptop.")
        EmptyState("No model inventory",
            "The custom inference engine and model-management interface are not implemented in this repository. Model names, quantization and load states will only appear when supplied by the host.")
        Eyebrow("MODEL DISCOVERY · BACKEND REQUIRED")
    }
}
