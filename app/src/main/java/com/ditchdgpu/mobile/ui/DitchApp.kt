package com.ditchdgpu.mobile.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.ditchdgpu.mobile.ui.screens.*
import com.ditchdgpu.mobile.ui.theme.DitchTheme
import com.ditchdgpu.mobile.ui.theme.LocalDitchColors

private enum class Dest(val label: String) {
    Chat("Chat"),
    Sessions("Sessions"),
    Models("Models"),
    Hardware("Host"),
    Settings("Settings"),
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DitchApp(vm: AppViewModel = viewModel()) {
    val state by vm.state.collectAsStateWithLifecycle()
    var current by remember { mutableStateOf(Dest.Chat) }

    DitchTheme(darkTheme = state.darkTheme) {
        val c = LocalDitchColors.current
        Scaffold(
            modifier = Modifier.fillMaxSize().background(c.canvas),
            containerColor = c.canvas,
            bottomBar = {
                NavigationBar(
                    containerColor = c.surface,
                    modifier = Modifier.navigationBarsPadding(),
                ) {
                    Dest.entries.forEach { dest ->
                        NavigationBarItem(
                            selected = current == dest,
                            onClick = { current = dest },
                            icon = { Text(dest.label.take(1), fontWeight = FontWeight.Bold) },
                            label = { Text(dest.label, fontSize = 11.sp) },
                        )
                    }
                }
            },
        ) { inner ->
            Box(modifier = Modifier.fillMaxSize().padding(inner)) {
                when (current) {
                    Dest.Chat -> ChatScreen(
                        state = state,
                        onSend = vm::sendMessage,
                        onStop = vm::stopGeneration,
                        onToggleMode = vm::toggleMode,
                        onOpenSettings = { current = Dest.Settings },
                        onDismissError = vm::clearError,
                    )
                    Dest.Sessions -> SessionsScreen(
                        state = state,
                        onSelect = { id -> vm.selectSession(id); current = Dest.Chat },
                        onCreate = { vm.createSession(); current = Dest.Chat },
                        onDelete = vm::deleteSession,
                        onRefresh = vm::refreshAll,
                        onOpenSettings = { current = Dest.Settings },
                    )
                    Dest.Models -> ModelsScreen(
                        state = state,
                        onRefresh = vm::refreshModels,
                        onSelect = vm::selectModel,
                        onOpenSettings = { current = Dest.Settings },
                    )
                    Dest.Hardware -> HardwareScreen(
                        state = state,
                        onRefresh = vm::refreshTelemetry,
                        onOpenSettings = { current = Dest.Settings },
                    )
                    Dest.Settings -> SettingsScreen(
                        state = state,
                        onPair = vm::pair,
                        onDisconnect = vm::disconnect,
                        onToggleTheme = vm::toggleTheme,
                        onToggleTokenSpeed = vm::toggleTokenSpeed,
                    )
                }
            }
        }

        val approval = state.pendingApprovals.firstOrNull()
        if (approval != null) {
            AlertDialog(
                onDismissRequest = { vm.decideApproval(approval, false) },
                containerColor = c.elevated,
                title = { Text("Approval required", color = c.textPrimary) },
                text = {
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(approval.summary, color = c.textPrimary, fontSize = 14.sp, fontWeight = FontWeight.Medium)
                        Text(
                            "Tool: ${approval.toolName} · SHA-256: ${approval.argsSha256.take(16)}",
                            color = c.textMuted,
                            fontSize = 11.sp,
                            fontFamily = FontFamily.Monospace,
                        )
                        val preview = approval.diffPreview ?: approval.argsJson
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .heightIn(max = 200.dp)
                                .border(1.dp, c.border, RoundedCornerShape(4.dp))
                                .background(c.canvas, RoundedCornerShape(4.dp))
                                .horizontalScroll(rememberScrollState())
                                .padding(8.dp),
                        ) {
                            Text(preview, color = c.textSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
                        }
                    }
                },
                dismissButton = {
                    OutlinedButton(onClick = { vm.decideApproval(approval, false) }, modifier = Modifier.heightIn(min = 48.dp)) {
                        Text("Deny", color = c.error)
                    }
                },
                confirmButton = {
                    Button(onClick = { vm.decideApproval(approval, true) }, modifier = Modifier.heightIn(min = 48.dp)) {
                        Text("Approve once")
                    }
                },
            )
        }
    }
}
