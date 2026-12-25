package com.ditchdgpu.mobile.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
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
                ToggleRow("Background Call Shortcut", state.backgroundCallShortcut, { onToggle("backgroundCallShortcut", it) })
                HairlineDivider()
                ToggleRow("OpenCode Session Delegator", state.sessionDelegator, { onToggle("sessionDelegator", it) })
                HairlineDivider()
                ToggleRow("Share Screen with Agents", state.shareScreenWithAgents, { onToggle("shareScreenWithAgents", it) })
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
                SettingRow(
                    title = "Preview Links In-App",
                    subtitle = "Uses secure sandboxed browser sheet when enabled.",
                    showChevron = true,
                    onClick = {},
                )
            }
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
    var notice by remember { mutableStateOf<String?>(null) }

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
                ToggleRow("Live Tuning", state.liveTuning, { onToggle("liveTuning", it) })
                HairlineDivider()
                SettingRow("Open Tuning Panel", onClick = { notice = "Tuning panel is active while Live Tuning is enabled." })
                HairlineDivider()
                SettingRow("Playgrounds", onClick = { notice = "Gesture tuning playgrounds ready." })
            }
            HelperText("Playgrounds let you tune spring curves and gesture thresholds.")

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
            HelperText("Outline every element; touch targets under 48 dp turn red")

            SectionHeader("Inspect")
            GroupedCard {
                SettingRow("App Log", onClick = { notice = "App Log viewer ready (0 errors)." })
                HairlineDivider()
                SettingRow("Network", onClick = { notice = "Network inspector ready." })
                HairlineDivider()
                SettingRow("Session Lab", onClick = { notice = "Session Lab loaded ${state.sessions.size} sessions." })
                HairlineDivider()
                SettingRow(
                    "Export Diagnostics",
                    subtitle = "Creates a zip bundle of logs and device info.",
                    onClick = { notice = "Diagnostics archive prepared locally." },
                )
                HairlineDivider()
                SettingRow(
                    "Server Details",
                    subtitle = state.serverId,
                    onClick = { notice = "Server ${state.serverId} (${state.hostUrl.ifBlank { state.endpointHint }})" },
                )
            }
        }
    }
}
