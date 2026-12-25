package com.ditchdgpu.mobile.ui.screens

import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.ditchdgpu.mobile.ui.UiState
import com.ditchdgpu.mobile.ui.theme.LocalDitchColors

@Composable
fun SettingsScreen(
    state: UiState,
    onPair: (url: String, code: String, deviceName: String) -> Unit,
    onDisconnect: () -> Unit,
    onToggleTheme: () -> Unit,
    onToggleTokenSpeed: () -> Unit,
) {
    val c = LocalDitchColors.current
    var url by remember(state.hostUrl) { mutableStateOf(state.hostUrl.ifBlank { "http://192.168.1.10:4190" }) }
    var code by remember { mutableStateOf("") }
    var deviceName by remember { mutableStateOf("Android companion") }

    ScreenColumn {
        ScreenTitle("Settings", "Host pairing, appearance, and display options.")
        StatusLine(if (state.isPaired) "Paired: ${state.hostUrl}" else "Not paired", state.isPaired)

        state.errorMessage?.let { Text(it, color = c.error, fontSize = 12.sp) }
        state.statusNotice?.let { Text(it, color = c.success, fontSize = 12.sp) }

        if (!state.isPaired) {
            OutlinedTextField(
                value = url,
                onValueChange = { url = it },
                label = { Text("Host URL") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            OutlinedTextField(
                value = code,
                onValueChange = { code = it },
                label = { Text("6-digit pairing code") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            OutlinedTextField(
                value = deviceName,
                onValueChange = { deviceName = it },
                label = { Text("Device name") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            Text(
                "Run `ditchd --listen 0.0.0.0:4190` and `ditch pair` on your laptop to get a one-time code.",
                color = c.textMuted,
                fontSize = 12.sp,
            )
            Button(
                onClick = { onPair(url, code, deviceName) },
                enabled = !state.isLoading && url.isNotBlank() && code.length >= 6,
                modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp),
            ) {
                Text(if (state.isLoading) "Pairing..." else "Pair with host")
            }
        } else {
            OutlinedButton(
                onClick = onDisconnect,
                modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp),
            ) {
                Text("Disconnect host", color = c.error)
            }
        }

        HorizontalDivider(color = c.border)

        Row(
            modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text("Dark theme", color = c.textPrimary, fontSize = 14.sp)
            Switch(checked = state.darkTheme, onCheckedChange = { onToggleTheme() })
        }

        Row(
            modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text("Show token speed", color = c.textPrimary, fontSize = 14.sp)
            Switch(checked = state.showTokenSpeed, onCheckedChange = { onToggleTokenSpeed() })
        }
    }
}
