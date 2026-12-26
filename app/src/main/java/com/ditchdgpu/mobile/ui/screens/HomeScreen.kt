package com.ditchdgpu.mobile.ui.screens

import android.content.Intent
import android.speech.RecognizerIntent
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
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
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.ditchdgpu.mobile.data.AppDefaults
import com.ditchdgpu.mobile.data.DitchSession
import com.ditchdgpu.mobile.data.ModelFilterMode
import com.ditchdgpu.mobile.data.ServerConnectionState
import com.ditchdgpu.mobile.data.VerbosityLevel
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
    onOpenFilesPicker: () -> Unit,
    onAddAttachment: (String) -> Unit,
    onRemoveAttachment: (String) -> Unit,
    onRecordCallEvent: (String) -> Unit,
    onSend: (String) -> Unit,
    onStop: () -> Unit,
    onDeleteSession: (DitchSession) -> Unit,
    onOpenConnections: () -> Unit,
    onClearError: () -> Unit = {},
) {
    val c = LocalDitchColors.current
    var draft by remember { mutableStateOf("") }
    var confirmDeleteActive by remember { mutableStateOf(false) }
    var showModelSheet by remember { mutableStateOf(false) }
    var showProjectsSheet by remember { mutableStateOf(false) }
    var showFilesSheet by remember { mutableStateOf(false) }
    var showAgentMenu by remember { mutableStateOf(false) }
    var modelQuery by remember { mutableStateOf("") }
    var projectQuery by remember { mutableStateOf("") }
    var fileQuery by remember { mutableStateOf("") }
    var statusTip by remember { mutableStateOf<String?>(null) }

    val speechLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.StartActivityForResult(),
    ) { result ->
        val matches = result.data?.getStringArrayListExtra(RecognizerIntent.EXTRA_RESULTS)
        val spoken = matches?.firstOrNull().orEmpty()
        if (spoken.isNotBlank()) {
            draft = if (draft.isBlank()) spoken else "$draft $spoken"
            onRecordCallEvent("Dictation (${spoken.length} chars)")
            statusTip = null
        }
    }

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
            trailing = if (state.activeSession != null) {
                {
                    Box(
                        modifier = Modifier
                            .size(44.dp)
                            .clip(CircleShape)
                            .clickable { confirmDeleteActive = true },
                        contentAlignment = Alignment.Center,
                    ) {
                        UiIcon(name = "trash", tint = c.textMuted, size = 18.dp)
                    }
                }
            } else {
                null
            },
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
                                if (isUser || msg.parts.isEmpty()) {
                                    Text(msg.content, color = c.textPrimary, fontSize = 14.sp, lineHeight = 20.sp)
                                } else {
                                    msg.parts.forEach { part ->
                                        when (part.kind) {
                                            "reasoning" -> if (state.showThinking && part.text.isNotBlank()) {
                                                Text(
                                                    "Thinking: ${part.text}",
                                                    color = c.textMuted,
                                                    fontSize = 12.sp,
                                                    lineHeight = 16.sp,
                                                )
                                            }
                                            "error" -> Text(
                                                part.text,
                                                color = c.error,
                                                fontSize = 13.sp,
                                            )
                                            "tool_call" -> {
                                                val dur = part.durationMs?.let { " ${it}ms" } ?: ""
                                                Text(
                                                    "• ${part.toolName} (${part.status}$dur)",
                                                    color = c.textSecondary,
                                                    fontSize = 12.sp,
                                                    fontFamily = FontFamily.Monospace,
                                                )
                                                if (state.verbosity != VerbosityLevel.Low) {
                                                    val body = part.diff ?: part.output
                                                    if (!body.isNullOrBlank()) {
                                                        val shown = if (state.verbosity == VerbosityLevel.High) body else body.lines().take(4).joinToString("\n")
                                                        Text(
                                                            shown,
                                                            color = c.textMuted,
                                                            fontSize = 11.sp,
                                                            fontFamily = FontFamily.Monospace,
                                                        )
                                                    }
                                                }
                                            }
                                            else -> if (part.text.isNotBlank()) {
                                                Text(part.text, color = c.textPrimary, fontSize = 14.sp, lineHeight = 20.sp)
                                            }
                                        }
                                    }
                                }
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
                    if (state.isBusy || state.streamingText.isNotEmpty() || state.streamingReasoning.isNotEmpty() || state.liveTools.isNotEmpty()) {
                        item {
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(16.dp))
                                    .background(c.surface)
                                    .padding(14.dp),
                                verticalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                if (state.showThinking && state.streamingReasoning.isNotBlank()) {
                                    Text(
                                        "Thinking: ${state.streamingReasoning}",
                                        color = c.textMuted,
                                        fontSize = 12.sp,
                                        lineHeight = 16.sp,
                                    )
                                }
                                state.liveTools.forEach { tool ->
                                    Text(
                                        "• ${tool.toolName} (${tool.status})",
                                        color = c.textSecondary,
                                        fontSize = 12.sp,
                                        fontFamily = FontFamily.Monospace,
                                    )
                                    if (state.verbosity != VerbosityLevel.Low) {
                                        val body = tool.diff ?: tool.output
                                        if (!body.isNullOrBlank()) {
                                            val shown = if (state.verbosity == VerbosityLevel.High) body else body.lines().take(4).joinToString("\n")
                                            Text(
                                                shown,
                                                color = c.textMuted,
                                                fontSize = 11.sp,
                                                fontFamily = FontFamily.Monospace,
                                            )
                                        }
                                    }
                                }
                                if (state.streamingText.isNotEmpty() || (state.streamingReasoning.isBlank() && state.liveTools.isEmpty())) {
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

        state.errorMessage?.let { err ->
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 12.dp, vertical = 4.dp)
                    .clip(RoundedCornerShape(12.dp))
                    .background(c.error.copy(alpha = 0.14f))
                    .border(1.dp, c.error.copy(alpha = 0.4f), RoundedCornerShape(12.dp))
                    .padding(horizontal = 12.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    text = err,
                    color = c.error,
                    fontSize = 12.sp,
                    maxLines = 3,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
                Text(
                    text = "Dismiss",
                    color = c.error,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.clickable { onClearError() }.padding(horizontal = 4.dp, vertical = 2.dp),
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
            if (state.attachments.isNotEmpty()) {
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    state.attachments.forEach { file ->
                        Row(
                            modifier = Modifier
                                .clip(RoundedCornerShape(12.dp))
                                .background(c.panel)
                                .clickable { onRemoveAttachment(file) }
                                .padding(horizontal = 10.dp, vertical = 4.dp),
                            horizontalArrangement = Arrangement.spacedBy(4.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(file.substringAfterLast('/'), color = c.textSecondary, fontSize = 12.sp, fontFamily = FontFamily.Monospace)
                            Text("×", color = c.textMuted, fontSize = 12.sp)
                        }
                    }
                }
            }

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
                    keyboardOptions = KeyboardOptions(
                        imeAction = if (state.returnKeySends) ImeAction.Send else ImeAction.Default,
                    ),
                    keyboardActions = KeyboardActions(
                        onSend = {
                            if (state.returnKeySends && !state.isBusy && draft.isNotBlank()) {
                                val text = draft
                                draft = ""
                                statusTip = null
                                onSend(text)
                            }
                        },
                    ),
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
                        .size(48.dp)
                        .clip(CircleShape)
                        .background(c.panel)
                        .clickable {
                            if (!state.isPaired) {
                                statusTip = "Pair your laptop host in Settings > Connections to attach workspace files."
                            } else {
                                fileQuery = ""
                                onOpenFilesPicker()
                                showFilesSheet = true
                            }
                        },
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
                            AppDefaults.agents.forEach { agent ->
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
                        overflow = TextOverflow.Ellipsis,
                    )
                    UiIcon(name = "chevron_down", tint = c.textSecondary, size = 14.dp)
                }

                Spacer(Modifier.weight(1f))

                if (state.dictation) {
                    Box(
                        modifier = Modifier
                            .size(48.dp)
                            .clip(CircleShape)
                            .clickable {
                                runCatching {
                                    val intent = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).apply {
                                        putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
                                        putExtra(RecognizerIntent.EXTRA_PROMPT, "Speak your prompt")
                                    }
                                    speechLauncher.launch(intent)
                                }.onFailure {
                                    statusTip = "On-device speech recognizer unavailable."
                                }
                            },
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

    if (confirmDeleteActive) {
        val target = state.activeSession
        if (target != null) {
            AlertDialog(
                onDismissRequest = { confirmDeleteActive = false },
                containerColor = c.elevated,
                title = { Text("Delete session?", color = c.textPrimary) },
                text = {
                    Text(
                        "\"${target.title}\" will be permanently removed from the host.",
                        color = c.textSecondary,
                        fontSize = 14.sp,
                    )
                },
                dismissButton = {
                    OutlinedButton(
                        onClick = { confirmDeleteActive = false },
                        modifier = Modifier.heightIn(min = 44.dp),
                    ) {
                        Text("Cancel", color = c.textPrimary)
                    }
                },
                confirmButton = {
                    Button(
                        onClick = {
                            confirmDeleteActive = false
                            onDeleteSession(target)
                        },
                        colors = ButtonDefaults.buttonColors(containerColor = c.error),
                        modifier = Modifier.heightIn(min = 44.dp),
                    ) {
                        Text("Delete")
                    }
                },
            )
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
                    val visibleByToggle = if (state.hideUnusedModels) {
                        state.availableModels.filter { model ->
                            val on = state.modelToggles[model] ?: true
                            when (state.modelFilterMode) {
                                ModelFilterMode.Hide -> on
                                ModelFilterMode.OnlyShow -> if (state.modelToggles.values.any { it }) on else true
                            }
                        }
                    } else {
                        state.availableModels
                    }
                    val filtered = visibleByToggle.filter {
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

    if (showFilesSheet) {
        ModalBottomSheet(
            onDismissRequest = { showFilesSheet = false },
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
                Text("Attach File", color = c.textPrimary, fontSize = 18.sp, fontWeight = FontWeight.SemiBold)
                val filtered = state.availableFiles.filter {
                    fileQuery.isBlank() || it.contains(fileQuery, ignoreCase = true)
                }.take(40)
                if (filtered.isEmpty()) {
                    Text("No matching workspace files.", color = c.textMuted, fontSize = 13.sp)
                } else {
                    Column(modifier = Modifier.heightIn(max = 260.dp)) {
                        filtered.forEach { file ->
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .heightIn(min = 48.dp)
                                    .clip(RoundedCornerShape(12.dp))
                                    .clickable {
                                        onAddAttachment(file)
                                        showFilesSheet = false
                                    }
                                    .padding(horizontal = 12.dp, vertical = 8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(file, color = c.textPrimary, fontSize = 13.sp, fontFamily = FontFamily.Monospace)
                            }
                        }
                    }
                }
                SearchPill(
                    value = fileQuery,
                    onValueChange = { fileQuery = it },
                    placeholder = "Search Files",
                )
            }
        }
    }
}
