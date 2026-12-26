package com.ditchdgpu.mobile.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.ditchdgpu.mobile.data.AppDefaults
import com.ditchdgpu.mobile.data.ModelFilterMode
import com.ditchdgpu.mobile.data.ServerConnectionState
import com.ditchdgpu.mobile.ui.UiState
import com.ditchdgpu.mobile.ui.components.*
import com.ditchdgpu.mobile.ui.theme.LocalDitchColors

@Composable
fun ConnectionsScreen(
    state: UiState,
    onBack: () -> Unit,
    onLoad: () -> Unit,
    onPair: (url: String, code: String, deviceName: String) -> Unit,
    onDisconnect: () -> Unit,
) {
    val c = LocalDitchColors.current
    var url by remember(state.hostUrl) { mutableStateOf(state.hostUrl) }
    var code by remember { mutableStateOf("") }
    var deviceName by remember { mutableStateOf("Android companion") }

    LaunchedEffect(Unit) { onLoad() }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(c.canvas)
            .navigationBarsPadding(),
    ) {
        MinimalTopBar(title = "Connections", navigationIcon = "back", onNavigationClick = onBack)

        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            if (state.connectionsLoading || state.isLoading) {
                Box(modifier = Modifier.fillMaxWidth().height(160.dp), contentAlignment = Alignment.Center) {
                    Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        CircularProgressIndicator(color = c.accent)
                        Text(if (state.isLoading) "Pairing with host..." else "Checking connections...", color = c.textSecondary, fontSize = 13.sp)
                    }
                }
            } else if (state.connections.isNotEmpty()) {
                SectionHeader("Active Connections")
                GroupedCard {
                    state.connections.forEachIndexed { idx, conn ->
                        if (idx > 0) HairlineDivider()
                        SettingRow(
                            title = conn.label,
                            subtitle = conn.endpoint,
                            trailingText = if (conn.online) "Online" else "Reconnecting",
                            showChevron = false,
                            onClick = {},
                        )
                    }
                }
                OutlinedButton(
                    onClick = onDisconnect,
                    modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp),
                ) {
                    Text("Disconnect Host", color = c.error)
                }
            } else {
                GroupedCard(modifier = Modifier.padding(0.dp)) {
                    Column(
                        modifier = Modifier.padding(16.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Text("No Active Connections", color = c.textPrimary, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                        Text("Pair over HTTPS using ditch pair --remote (persistent encrypted opentunnel.xyz link) or a TLS reverse proxy. Non-localhost plain HTTP is blocked by Android network security; for USB testing use adb reverse tcp:4190 tcp:4190 and http://127.0.0.1:4190.", color = c.textSecondary, fontSize = 13.sp)
                    }
                }

                SectionHeader("Pair Laptop Host")
                OutlinedTextField(
                    value = url,
                    onValueChange = { url = it },
                    label = { Text("Host URL") },
                    placeholder = { Text("https://host.example.com or http://127.0.0.1:4190") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                OutlinedTextField(
                    value = code,
                    onValueChange = { code = it },
                    label = { Text("6-digit Pairing Code") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                OutlinedTextField(
                    value = deviceName,
                    onValueChange = { deviceName = it },
                    label = { Text("Device Name") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                state.errorMessage?.let { Text(it, color = c.error, fontSize = 12.sp) }
                Button(
                    onClick = { onPair(url.trim().trimEnd('/'), code.trim(), deviceName.trim()) },
                    enabled = !state.isLoading && url.isNotBlank() && code.trim().length >= 6,
                    modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp),
                ) {
                    Text(if (state.isLoading) "Pairing..." else "Pair Host")
                }
            }
        }
    }
}

@Composable
fun ModelsSettingsScreen(
    state: UiState,
    onBack: () -> Unit,
    onSelectFilterMode: (ModelFilterMode) -> Unit,
    onToggleModel: (String) -> Unit,
    onShowEveryModel: () -> Unit,
    onLoadModels: () -> Unit,
) {
    val c = LocalDitchColors.current
    LaunchedEffect(Unit) { onLoadModels() }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(c.canvas)
            .navigationBarsPadding(),
    ) {
        MinimalTopBar(title = "Models", navigationIcon = "back", onNavigationClick = onBack)

        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            SegmentedControl(
                options = ModelFilterMode.entries.map { it.label },
                selectedIndex = ModelFilterMode.entries.indexOf(state.modelFilterMode),
                onSelect = { onSelectFilterMode(ModelFilterMode.entries[it]) },
            )
            HelperText(state.modelFilterMode.helper)

            GroupedCard {
                SettingRow(
                    title = "Show Every Model",
                    leadingIcon = "check",
                    showChevron = false,
                    onClick = onShowEveryModel,
                )
            }

            SectionHeader("Available Models")
            if (state.modelsLoading) {
                Box(modifier = Modifier.fillMaxWidth().height(120.dp), contentAlignment = Alignment.Center) {
                    CircularProgressIndicator(color = c.accent)
                }
            } else if (state.availableModels.isEmpty()) {
                GroupedCard {
                    val emptyMsg = when {
                        !state.isPaired -> "Pair a host in Connections to load models."
                        !state.errorMessage.isNullOrBlank() -> state.errorMessage
                        else -> "No models reported by host."
                    }
                    Text(
                        emptyMsg,
                        color = if (!state.errorMessage.isNullOrBlank() && state.isPaired) c.error else c.textSecondary,
                        fontSize = 13.sp,
                        modifier = Modifier.padding(16.dp),
                    )
                }
            } else {
                GroupedCard {
                    state.availableModels.forEachIndexed { idx, model ->
                        if (idx > 0) HairlineDivider()
                        ToggleRow(
                            title = model,
                            checked = state.modelToggles[model] ?: true,
                            onCheckedChange = { onToggleModel(model) },
                        )
                    }
                }
            }
        }
    }
}

@Composable
fun VoiceScreen(
    state: UiState,
    onBack: () -> Unit,
    onToggleVoice: (Boolean) -> Unit,
) {
    val c = LocalDitchColors.current
    var showHistoryMsg by remember { mutableStateOf(false) }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(c.canvas)
            .navigationBarsPadding(),
    ) {
        MinimalTopBar(title = "Voice", navigationIcon = "back", onNavigationClick = onBack)

        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(16.dp))
                    .background(c.surface)
                    .padding(vertical = 24.dp, horizontal = 16.dp),
            ) {
                WaveformView(
                    connectionState = if (state.enableVoice) ServerConnectionState.Reconnecting else ServerConnectionState.Online,
                    height = 56.dp,
                )
            }

            GroupedCard {
                ToggleRow("Enable Voice", state.enableVoice, onToggleVoice)
            }
            HelperText("Uses on-device Android speech and text-to-speech. Audio stays on your device.")

            SectionHeader("Calls")
            GroupedCard {
                SettingRow(
                    title = "Call History",
                    subtitle = if (showHistoryMsg) {
                        if (state.callHistory.isEmpty()) "No calls recorded yet."
                        else state.callHistory.takeLast(5).joinToString("\n")
                    } else null,
                    leadingIcon = "wave",
                    onClick = { showHistoryMsg = !showHistoryMsg },
                )
            }
        }
    }
}

@Composable
fun NotificationsScreen(
    state: UiState,
    onBack: () -> Unit,
    onToggleNotifications: (Boolean) -> Unit,
    onSelectNotifyAbout: (String) -> Unit,
) {
    val c = LocalDitchColors.current
    var showMenu by remember { mutableStateOf(false) }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(c.canvas)
            .navigationBarsPadding(),
    ) {
        MinimalTopBar(title = "Notifications", navigationIcon = "back", onNavigationClick = onBack)

        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            SectionHeader(state.serverId)
            GroupedCard {
                ToggleRow("Notifications", state.notificationsEnabled, onToggleNotifications)
                HairlineDivider()
                Box {
                    SettingRow(
                        title = "Notify About",
                        trailingText = "${state.notifyAbout} ▾",
                        showChevron = false,
                        onClick = { showMenu = true },
                    )
                    DropdownMenu(
                        expanded = showMenu,
                        onDismissRequest = { showMenu = false },
                        containerColor = c.elevated,
                    ) {
                        listOf("Everything", "Approvals & Errors", "Completions Only", "Muted").forEach { opt ->
                            DropdownMenuItem(
                                text = { Text(opt, color = c.textPrimary) },
                                onClick = { onSelectNotifyAbout(opt); showMenu = false },
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
fun WhatsNewScreen(onBack: () -> Unit) {
    val c = LocalDitchColors.current
    val grouped = AppDefaults.changelog.groupBy { it.date }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(c.canvas)
            .navigationBarsPadding(),
    ) {
        MinimalTopBar(title = "What's New", navigationIcon = "back", onNavigationClick = onBack)

        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            grouped.forEach { (date, entries) ->
                SectionHeader(date)
                entries.forEach { entry ->
                    GroupedCard {
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(14.dp),
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                            verticalAlignment = Alignment.Top,
                        ) {
                            BadgeIcon(icon = entry.iconKey, color = Color(entry.badgeColorHex), size = 40.dp)
                            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                                Text(entry.title, color = c.textPrimary, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                                Text(entry.description, color = c.textSecondary, fontSize = 13.sp, lineHeight = 18.sp)
                            }
                        }
                    }
                }
            }
        }
    }
}
