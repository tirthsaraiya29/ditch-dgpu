package com.ditchdgpu.mobile.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.ditchdgpu.mobile.data.SampleData
import com.ditchdgpu.mobile.data.ServerConnectionState
import com.ditchdgpu.mobile.ui.UiState
import com.ditchdgpu.mobile.ui.components.*
import com.ditchdgpu.mobile.ui.theme.LocalDitchColors

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun HomeScreen(
    state: UiState,
    onOpenDrawer: () -> Unit,
    onSelectProject: (String) -> Unit,
    onSelectAgent: (String) -> Unit,
    onSelectModel: (String) -> Unit,
    onOpenModelPicker: () -> Unit,
    onSend: (String) -> Unit,
    onStop: () -> Unit,
    onOpenConnections: () -> Unit,
) {
    val c = LocalDitchColors.current
    var draft by remember { mutableStateOf("") }
    var showModelSheet by remember { mutableStateOf(false) }
    var showProjectsSheet by remember { mutableStateOf(false) }
    var showAgentMenu by remember { mutableStateOf(false) }
    var modelQuery by remember { mutableStateOf("") }
    var projectQuery by remember { mutableStateOf("") }
    var statusTip by remember { mutableStateOf<String?>(null) }

    val activeMessages = state.activeSession?.messages.orEmpty()

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(c.canvas)
            .imePadding()
            .navigationBarsPadding(),
    ) {
        MinimalTopBar(
            title = state.activeSession?.title ?: "New Session",
            subtitle = state.selectedProject,
            navigationIcon = "menu",
            onNavigationClick = onOpenDrawer,
        )

        Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
            if (activeMessages.isEmpty() && !state.isBusy) {
                Column(
                    modifier = Modifier
                        .align(Alignment.BottomStart)
                        .fillMaxWidth()
                        .padding(horizontal = 16.dp, vertical = 10.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    state.projects.take(4).forEach { project ->
                        val selected = project.name == state.selectedProject
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .heightIn(min = 48.dp)
                                .clip(RoundedCornerShape(14.dp))
                                .background(if (selected) c.surface else Color.Transparent)
                                .clickable { onSelectProject(project.name) }
                                .padding(horizontal = 14.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            UiIcon(
                                name = "folder",
                                tint = if (selected) c.textPrimary else c.textSecondary,
                                size = 19.dp,
                            )
                            Text(
                                text = project.name,
                                color = if (selected) c.textPrimary else c.textSecondary,
                                fontSize = 15.sp,
                                fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
                            )
                        }
                    }
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(min = 48.dp)
                            .clip(RoundedCornerShape(14.dp))
                            .clickable { showProjectsSheet = true }
                            .padding(horizontal = 14.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        UiIcon(name = "search", tint = c.textMuted, size = 18.dp)
                        Text("All Projects", color = c.textSecondary, fontSize = 15.sp)
                    }
                }
            } else {
                LazyColumn(
                    modifier = Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(16.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    items(activeMessages, key = { it.id }) { msg ->
                        val isUser = msg.role == "user"
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = if (isUser) Arrangement.End else Arrangement.Start,
                        ) {
                            Column(
                                modifier = Modifier
                                    .widthIn(max = 310.dp)
                                    .clip(RoundedCornerShape(16.dp))
                                    .background(if (isUser) c.panel else c.surface)
                                    .padding(horizontal = 14.dp, vertical = 10.dp),
                                verticalArrangement = Arrangement.spacedBy(4.dp),
                            ) {
                                Text(msg.content, color = c.textPrimary, fontSize = 14.sp, lineHeight = 20.sp)
                                if (!isUser && state.showTokenSpeed && msg.tokensPerSec != null) {
                                    Text(
                                        "%.1f tok/s".format(msg.tokensPerSec),
                                        color = c.textMuted,
                                        fontSize = 11.sp,
                                        fontFamily = FontFamily.Monospace,
                                    )
                                }
                            }
                        }
                    }
                    if (state.isBusy || state.streamingText.isNotEmpty()) {
                        item {
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(16.dp))
                                    .background(c.surface)
                                    .padding(14.dp),
                            ) {
                                Text(
                                    state.streamingText.ifEmpty { "Thinking..." },
                                    color = c.textPrimary,
                                    fontSize = 14.sp,
                                )
                            }
                        }
                    }
                }
            }
        }

        if (state.connectionState != ServerConnectionState.Online) {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(bottom = 8.dp),
                contentAlignment = Alignment.Center,
            ) {
                ConnectionBannerPill(
                    serverId = state.serverId,
                    connectionState = state.connectionState,
                    onClick = onOpenConnections,
                )
            }
        }

        statusTip?.let { tip ->
            Text(
                text = tip,
                color = c.textSecondary,
                fontSize = 12.sp,
                modifier = Modifier.padding(horizontal = 20.dp, vertical = 4.dp),
            )
        }

        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 12.dp, vertical = 8.dp)
                .clip(RoundedCornerShape(20.dp))
                .background(c.surface)
                .border(1.dp, c.border, RoundedCornerShape(20.dp))
                .padding(horizontal = 14.dp, vertical = 10.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Box(modifier = Modifier.fillMaxWidth().heightIn(min = 36.dp)) {
                if (draft.isEmpty()) {
                    Text("Message", color = c.textMuted, fontSize = 16.sp)
                }
                BasicTextField(
                    value = draft,
                    onValueChange = { draft = it },
                    textStyle = TextStyle(color = c.textPrimary, fontSize = 16.sp, lineHeight = 22.sp),
                    cursorBrush = SolidColor(c.accent),
                    maxLines = 5,
                    modifier = Modifier.fillMaxWidth(),
                )
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Box(
                    modifier = Modifier
                        .size(40.dp)
                        .clip(CircleShape)
                        .background(c.panel)
                        .clickable { statusTip = "Context attachment ready when host is paired." },
                    contentAlignment = Alignment.Center,
                ) {
                    UiIcon(name = "plus", tint = c.textPrimary, size = 18.dp)
                }

                if (state.agentSelection) {
                    Box {
                        Row(
                            modifier = Modifier
                                .heightIn(min = 40.dp)
                                .clip(RoundedCornerShape(20.dp))
                                .background(c.panel)
                                .clickable { showAgentMenu = true }
                                .padding(horizontal = 12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(4.dp),
                        ) {
                            Text(state.selectedAgent, color = c.textPrimary, fontSize = 13.sp, fontWeight = FontWeight.Medium)
                            UiIcon(name = "chevron_down", tint = c.textSecondary, size = 14.dp)
                        }
                        DropdownMenu(
                            expanded = showAgentMenu,
                            onDismissRequest = { showAgentMenu = false },
                            containerColor = c.elevated,
                        ) {
                            SampleData.agents.forEach { agent ->
                                DropdownMenuItem(
                                    text = { Text(agent, color = c.textPrimary) },
                                    onClick = { onSelectAgent(agent); showAgentMenu = false },
                                )
                            }
                        }
                    }
                }

                Row(
                    modifier = Modifier
                        .weight(1f, fill = false)
                        .heightIn(min = 40.dp)
                        .clip(RoundedCornerShape(20.dp))
                        .background(c.panel)
                        .clickable {
                            modelQuery = ""
                            onOpenModelPicker()
                            showModelSheet = true
                        }
                        .padding(horizontal = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Text(
                        state.selectedModel,
                        color = c.textPrimary,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Medium,
                        maxLines = 1,
                    )
                    UiIcon(name = "chevron_down", tint = c.textSecondary, size = 14.dp)
                }

                Spacer(Modifier.weight(1f))

                if (state.dictation) {
                    Box(
                        modifier = Modifier
                            .size(40.dp)
                            .clip(CircleShape)
                            .clickable { statusTip = "Dictation listening preview (enable Voice in Settings)." },
                        contentAlignment = Alignment.Center,
                    ) {
                        UiIcon(name = "mic", tint = c.textSecondary, size = 20.dp)
                    }
                }

                Box(
                    modifier = Modifier
                        .size(40.dp)
                        .clip(RoundedCornerShape(12.dp))
                        .background(if (draft.isNotBlank() || state.isBusy) c.accent else c.panel)
                        .clickable {
                            if (state.isBusy) {
                                onStop()
                            } else if (draft.isNotBlank()) {
                                val text = draft
                                draft = ""
                                statusTip = null
                                onSend(text)
                            }
                        },
                    contentAlignment = Alignment.Center,
                ) {
                    UiIcon(
                        name = if (state.isBusy) "cloud_off" else "arrow_up",
                        tint = if (draft.isNotBlank() || state.isBusy) c.accentInk else c.textMuted,
                        size = 19.dp,
                    )
                }
            }
        }
    }

    if (showModelSheet) {
        ModalBottomSheet(
            onDismissRequest = { showModelSheet = false },
            containerColor = c.surface,
            shape = RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp),
            dragHandle = { SheetHandle() },
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .navigationBarsPadding()
                    .padding(horizontal = 16.dp)
                    .padding(bottom = 16.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Text("Select Model", color = c.textPrimary, fontSize = 18.sp, fontWeight = FontWeight.SemiBold)
                if (state.modelsLoading) {
                    Box(
                        modifier = Modifier.fillMaxWidth().height(180.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        CircularProgressIndicator(color = c.accent)
                    }
                } else {
                    val filtered = state.availableModels.filter {
                        modelQuery.isBlank() || it.contains(modelQuery, ignoreCase = true)
                    }
                    Column(
                        modifier = Modifier.heightIn(max = 260.dp),
                        verticalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        filtered.forEach { model ->
                            val selected = model == state.selectedModel
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .heightIn(min = 48.dp)
                                    .clip(RoundedCornerShape(12.dp))
                                    .background(if (selected) c.panel else Color.Transparent)
                                    .clickable {
                                        onSelectModel(model)
                                        showModelSheet = false
                                    }
                                    .padding(horizontal = 14.dp, vertical = 10.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.SpaceBetween,
                            ) {
                                Text(model, color = c.textPrimary, fontSize = 14.sp, fontFamily = FontFamily.Monospace)
                                if (selected) UiIcon(name = "check", tint = c.accent, size = 18.dp)
                            }
                        }
                    }
                }
                SearchPill(
                    value = modelQuery,
                    onValueChange = { modelQuery = it },
                    placeholder = "Search Models",
                )
            }
        }
    }

    if (showProjectsSheet) {
        ModalBottomSheet(
            onDismissRequest = { showProjectsSheet = false },
            containerColor = c.surface,
            shape = RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp),
            dragHandle = { SheetHandle() },
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .navigationBarsPadding()
                    .padding(horizontal = 16.dp)
                    .padding(bottom = 16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Text("All Projects", color = c.textPrimary, fontSize = 18.sp, fontWeight = FontWeight.SemiBold)
                val filtered = state.projects.filter {
                    projectQuery.isBlank() || it.name.contains(projectQuery, ignoreCase = true)
                }
                filtered.forEach { p ->
                    val selected = p.name == state.selectedProject
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(min = 48.dp)
                            .clip(RoundedCornerShape(12.dp))
                            .background(if (selected) c.panel else Color.Transparent)
                            .clickable {
                                onSelectProject(p.name)
                                showProjectsSheet = false
                            }
                            .padding(horizontal = 12.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        UiIcon(name = "folder", tint = c.textSecondary, size = 18.dp)
                        Column(modifier = Modifier.weight(1f)) {
                            Text(p.name, color = c.textPrimary, fontSize = 15.sp, fontWeight = FontWeight.Medium)
                            Text("${p.path} · ${p.branch}", color = c.textMuted, fontSize = 12.sp, fontFamily = FontFamily.Monospace)
                        }
                        if (selected) UiIcon(name = "check", tint = c.accent, size = 18.dp)
                    }
                }
                SearchPill(
                    value = projectQuery,
                    onValueChange = { projectQuery = it },
                    placeholder = "Search Projects",
                )
            }
        }
    }
}
