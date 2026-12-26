package com.ditchdgpu.mobile.ui.screens

import android.content.Intent
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.FileProvider
import com.ditchdgpu.mobile.data.DiagnosticsLog
import com.ditchdgpu.mobile.data.SlowMotionScale
import com.ditchdgpu.mobile.ui.UiState
import com.ditchdgpu.mobile.ui.components.*
import com.ditchdgpu.mobile.ui.theme.LocalDitchColors
import kotlin.math.roundToInt

@Composable
fun ExperimentalScreen(
    state: UiState,
    onBack: () -> Unit,
    onToggle: (String, Boolean) -> Unit,
    onVolumeChange: (Float) -> Unit,
) {
    val c = LocalDitchColors.current

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(c.canvas)
            .navigationBarsPadding(),
    ) {
        MinimalTopBar(title = "Experimental", navigationIcon = "back", onNavigationClick = onBack)

        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            SectionHeader("Composer")
            GroupedCard {
                ToggleRow("Hide Unused Models", state.hideUnusedModels, { onToggle("hideUnusedModels", it) })
                HairlineDivider()
                ToggleRow("Auto-Accept Permissions", state.autoAcceptPermissions, { onToggle("autoAcceptPermissions", it) })
            }

            SectionHeader("Calls")
            GroupedCard {
                ToggleRow(
                    title = "Background Call Shortcut",
                    checked = state.backgroundCallShortcut,
                    onCheckedChange = { onToggle("backgroundCallShortcut", it) },
                    subtitle = "Not implemented yet",
                    enabled = false,
                )
                HairlineDivider()
                ToggleRow(
                    title = "Ditch Session Delegator",
                    checked = state.sessionDelegator,
                    onCheckedChange = { onToggle("sessionDelegator", it) },
                    subtitle = "Not implemented yet",
                    enabled = false,
                )
                HairlineDivider()
                ToggleRow(
                    title = "Share Screen with Agents",
                    checked = state.shareScreenWithAgents,
                    onCheckedChange = { onToggle("shareScreenWithAgents", it) },
                    subtitle = "Not implemented yet",
                    enabled = false,
                )
            }

            SectionHeader("Drawer")
            GroupedCard {
                ToggleRow("Inbox Sidebar", state.inboxSidebar, { onToggle("inboxSidebar", it) })
                HairlineDivider()
                ToggleRow("Session List Options", state.sessionListOptions, { onToggle("sessionListOptions", it) })
                HairlineDivider()
                ToggleRow("Session Live Updates", state.sessionLiveUpdates, { onToggle("sessionLiveUpdates", it) })
                HairlineDivider()
                ToggleRow("Sound Effects", state.soundEffects, { onToggle("soundEffects", it) })
                HairlineDivider()
                ToggleRow("Open Links by Server Address", state.openLinksByServerAddress, { onToggle("openLinksByServerAddress", it) })
                HairlineDivider()
                Column(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Text("Volume", color = c.textPrimary, fontSize = 15.sp)
                        Text("${(state.soundVolume * 100).roundToInt()}%", color = c.textSecondary, fontSize = 13.sp)
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        UiIcon(name = "speaker", tint = c.textMuted, size = 16.dp)
                        Slider(
                            value = state.soundVolume,
                            onValueChange = onVolumeChange,
                            modifier = Modifier.weight(1f),
                            colors = SliderDefaults.colors(
                                thumbColor = c.accent,
                                activeTrackColor = c.accent,
                                inactiveTrackColor = c.panel,
                            ),
                        )
                        UiIcon(name = "speaker", tint = c.textPrimary, size = 20.dp)
                    }
                }
                HairlineDivider()
                ToggleRow("Send Sound", state.sendSound, { onToggle("sendSound", it) })
            }

            SectionHeader("In-App Browser")
            GroupedCard {
                ToggleRow(
                    title = "Preview Links In-App",
                    checked = state.previewLinksInApp,
                    onCheckedChange = { onToggle("previewLinksInApp", it) },
                )
            }
            HelperText("Opens links in a sandboxed browser sheet instead of switching apps.")
        }
    }
}

@Composable
fun DeveloperScreen(
    state: UiState,
    onBack: () -> Unit,
    onToggle: (String, Boolean) -> Unit,
    onSelectSlowMotion: (SlowMotionScale) -> Unit,
) {
    val c = LocalDitchColors.current
    val context = LocalContext.current
    var notice by remember { mutableStateOf<String?>(null) }
    var dialogTitle by remember { mutableStateOf<String?>(null) }
    var dialogBody by remember { mutableStateOf("") }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(c.canvas)
            .navigationBarsPadding(),
    ) {
        MinimalTopBar(title = "Developer", navigationIcon = "back", onNavigationClick = onBack)

        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            notice?.let { HelperText(it) }

            GroupedCard {
                ToggleRow("Record Diagnostics", state.recordDiagnostics, { onToggle("recordDiagnostics", it) })
                HairlineDivider()
                ToggleRow("Demo Call Audio", state.demoCallAudio, { onToggle("demoCallAudio", it) })
                HairlineDivider()
                SettingRow(
                    title = "Troubleshooting",
                    onClick = { notice = "Upload diagnostics and recent voice calls when reporting bugs." },
                )
            }
            HelperText("Diagnostics include recent logs and anonymized voice call timings.")

            SectionHeader("Tuning")
            GroupedCard {
                ToggleRow(
                    title = "Live Tuning",
                    checked = state.liveTuning,
                    onCheckedChange = { onToggle("liveTuning", it) },
                    subtitle = "Not implemented yet",
                    enabled = false,
                )
                HairlineDivider()
                SettingRow("Open Tuning Panel", onClick = {
                    dialogTitle = "Live Tuning"
                    dialogBody = "Motion enabled: ${state.motionMaster}\nSlow motion: ${state.slowMotion.label}\nPerformance HUD: ${state.performanceHud}\nLayout bounds: ${state.layoutBounds}"
                })
                HairlineDivider()
                SettingRow("Playgrounds", onClick = {
                    dialogTitle = "Motion Playground"
                    dialogBody = "Current motion factor: ${if (state.motionMaster) state.slowMotion.factor else 0f}x\nToggle Motion and Rendering or pick a Slow Motion scale above to inspect transitions."
                })
            }
            HelperText("Playgrounds let you inspect motion and rendering settings.")

            SectionHeader("Motion and Rendering")
            GroupedCard {
                ToggleRow("Motion and Rendering", state.motionMaster, { onToggle("motionMaster", it) })
            }
            Text("Slow Motion", color = c.textPrimary, fontSize = 14.sp, modifier = Modifier.padding(start = 4.dp))
            SegmentedControl(
                options = SlowMotionScale.entries.map { it.label },
                selectedIndex = SlowMotionScale.entries.indexOf(state.slowMotion),
                onSelect = { onSelectSlowMotion(SlowMotionScale.entries[it]) },
            )
            GroupedCard {
                ToggleRow("Performance HUD", state.performanceHud, { onToggle("performanceHud", it) })
                HairlineDivider()
                ToggleRow("Layout Bounds", state.layoutBounds, { onToggle("layoutBounds", it) })
            }
            HelperText("Draws a red border around the app viewport when enabled.")

            SectionHeader("Inspect")
            GroupedCard {
                SettingRow("App Log", onClick = {
                    val logs = DiagnosticsLog.snapshotLogs()
                    dialogTitle = "App Log (${logs.size})"
                    dialogBody = if (logs.isEmpty()) "No app log entries recorded." else logs.takeLast(40).joinToString("\n") { "[${it.level}] ${it.tag}: ${it.message}" }
                })
                HairlineDivider()
                SettingRow("Network", onClick = {
                    val calls = DiagnosticsLog.snapshotNetwork()
                    dialogTitle = "Network Log (${calls.size})"
                    dialogBody = if (calls.isEmpty()) "No HTTP requests recorded yet." else calls.takeLast(40).joinToString("\n") { "${it.method} ${it.path} -> ${it.statusCode} (${it.durationMs}ms)${it.error?.let { e -> " [$e]" } ?: ""}" }
                })
                HairlineDivider()
                SettingRow("Session Lab", onClick = {
                    dialogTitle = "Session Lab (${state.sessions.size})"
                    dialogBody = if (state.sessions.isEmpty()) "No sessions loaded." else state.sessions.joinToString("\n") { "${it.id.take(8)}  ${it.title} (${it.messages.size} msgs, ${it.agentMode})" }
                })
                HairlineDivider()
                SettingRow(
                    "Export Diagnostics",
                    subtitle = "Creates a zip bundle of logs and device info.",
                    onClick = {
                        runCatching {
                            val zip = DiagnosticsLog.exportZip(context, state.serverId, state.hostUrl.ifBlank { state.endpointHint })
                            val uri = FileProvider.getUriForFile(context, "${context.packageName}.fileprovider", zip)
                            val share = Intent(Intent.ACTION_SEND).apply {
                                type = "application/zip"
                                putExtra(Intent.EXTRA_STREAM, uri)
                                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                            }
                            context.startActivity(Intent.createChooser(share, "Export diagnostics"))
                            "Diagnostics zip ready: ${zip.name}"
                        }.onSuccess { notice = it }
                            .onFailure { notice = "Export failed: ${it.message}" }
                    },
                )
                HairlineDivider()
                SettingRow(
                    "Server Details",
                    subtitle = state.serverId,
                    onClick = {
                        val tel = state.telemetry
                        dialogTitle = "Server Details"
                        dialogBody = buildString {
                            appendLine("Host: ${state.hostUrl.ifBlank { "Not paired" }}")
                            appendLine("State: ${state.connectionState.name}")
                            appendLine("Model: ${state.selectedModel}")
                            if (tel != null) {
                                appendLine("CPU cores: ${tel.cpuCores}")
                                appendLine("RAM: ${tel.memoryUsedMib}/${tel.memoryTotalMib} MiB")
                                appendLine("Endpoint reachable: ${tel.inferenceReachable}")
                            }
                        }.trim()
                    },
                )
            }
        }
    }

    if (dialogTitle != null) {
        AlertDialog(
            onDismissRequest = { dialogTitle = null },
            containerColor = c.elevated,
            title = { Text(dialogTitle.orEmpty(), color = c.textPrimary) },
            text = {
                Text(
                    dialogBody,
                    color = c.textSecondary,
                    fontSize = 12.sp,
                    fontFamily = FontFamily.Monospace,
                    modifier = Modifier.heightIn(max = 360.dp).verticalScroll(rememberScrollState()),
                )
            },
            confirmButton = {
                TextButton(onClick = { dialogTitle = null }) {
                    Text("Close", color = c.textPrimary)
                }
            },
        )
    }
}
