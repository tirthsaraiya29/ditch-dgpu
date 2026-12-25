package com.ditchdgpu.mobile.ui.screens

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import com.ditchdgpu.mobile.ui.theme.TextMuted

@Composable
fun ChatScreen() {
    ScreenColumn {
        HostStatusLine()
        ScreenTitle("New session",
            "A mobile control surface for the inference and agent runtime on your laptop.")
        EmptyState(
            "No host connected",
            "The repository does not yet contain a host service, discovery protocol or pairing API. Chat is intentionally unavailable until an authenticated host connection exists."
        )
        OutlinedTextField(
            value = "",
            onValueChange = {},
            enabled = false,
            modifier = Modifier.fillMaxWidth(),
            placeholder = { Text("Connect a host to start a session", color = TextMuted) },
            minLines = 2
        )
        Eyebrow("CHAT TRANSPORT · NOT IMPLEMENTED")
    }
}
