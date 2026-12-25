package com.ditchdgpu.mobile.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.ditchdgpu.mobile.data.DitchMessagePart
import com.ditchdgpu.mobile.ui.UiState
import com.ditchdgpu.mobile.ui.theme.LocalDitchColors

@Composable
fun ChatScreen(
    state: UiState,
    onSend: (String) -> Unit,
    onStop: () -> Unit,
    onToggleMode: () -> Unit,
    onOpenSettings: () -> Unit,
    onDismissError: () -> Unit,
) {
    val c = LocalDitchColors.current
    var draft by remember { mutableStateOf("") }
    val listState = rememberLazyListState()
    val visibleMessages = state.activeSession?.messages?.filter { it.role == "user" || it.role == "assistant" }.orEmpty()

    LaunchedEffect(visibleMessages.size, state.streamingText.length) {
        if (visibleMessages.isNotEmpty() || state.streamingText.isNotEmpty()) {
            listState.animateScrollToItem(listState.layoutInfo.totalItemsCount.coerceAtLeast(1) - 1)
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(c.canvas)
            .imePadding(),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(c.surface)
                .border(1.dp, c.border)
                .padding(horizontal = 12.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    state.activeSession?.title ?: "New session",
                    color = c.textPrimary,
                    fontSize = 15.sp,
                    fontWeight = FontWeight.SemiBold,
                    maxLines = 1,
                )
                Text(
                    if (state.isPaired) {
                        if (state.isConnected) "Connected" else "Reconnecting"
                    } else "Not paired",
                    color = if (state.isConnected) c.success else c.warning,
                    fontSize = 11.sp,
                )
            }
            OutlinedButton(onClick = onToggleMode, modifier = Modifier.heightIn(min = 44.dp)) {
                Text(if (state.agentMode == "build") "Build" else "Plan")
            }
        }

        state.errorMessage?.let {
            Box(Modifier.padding(12.dp)) { ErrorBanner(it, onDismissError) }
        }

        if (!state.isPaired) {
            Box(Modifier.weight(1f).padding(16.dp)) {
                EmptyState(
                    "No host paired",
                    "Start ditchd on your laptop, generate a 6-digit pairing code with ditch pair, and enter it in Settings.",
                    actionLabel = "Open Settings",
                    onAction = onOpenSettings,
                )
            }
        } else {
            LazyColumn(
                state = listState,
                modifier = Modifier.weight(1f).fillMaxWidth(),
                contentPadding = PaddingValues(12.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                if (visibleMessages.isEmpty() && !state.isBusy) {
                    item {
                        EmptyState(
                            "Ready for a task",
                            "Send a message below to inspect, edit, or test code on your paired laptop.",
                        )
                    }
                }
                items(visibleMessages, key = { it.id }) { msg ->
                    val isUser = msg.role == "user"
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .border(1.dp, c.border, RoundedCornerShape(6.dp))
                            .background(if (isUser) c.panel else c.surface, RoundedCornerShape(6.dp))
                            .padding(12.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            Text(if (isUser) "You" else "Assistant", color = c.textSecondary, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                            if (!isUser && state.showTokenSpeed && msg.tokensPerSec != null) {
                                Text("%.1f tok/s".format(msg.tokensPerSec), color = c.textMuted, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
                            }
                        }
                        if (isUser) {
                            Text(msg.content, color = c.textPrimary, fontSize = 14.sp)
                        } else {
                            msg.parts.forEach { part ->
                                when (part.kind) {
                                    "reasoning" -> Text(
                                        "Reasoning: ${part.text}",
                                        color = c.textMuted,
                                        fontSize = 12.sp,
                                    )
                                    "error" -> Text(part.text, color = c.error, fontSize = 13.sp)
                                    "tool_call" -> ToolPartCard(part)
                                    else -> Text(part.text, color = c.textPrimary, fontSize = 14.sp)
                                }
                            }
                        }
                    }
                }
                if (state.isBusy || state.streamingText.isNotEmpty() || state.liveTools.isNotEmpty()) {
                    item {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .border(1.dp, c.warning, RoundedCornerShape(6.dp))
                                .background(c.surface, RoundedCornerShape(6.dp))
                                .padding(12.dp),
                            verticalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            Text("Assistant (streaming)", color = c.warning, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                            if (state.streamingText.isNotEmpty()) {
                                Text(state.streamingText, color = c.textPrimary, fontSize = 14.sp)
                            }
                            state.liveTools.forEach { ToolPartCard(it) }
                        }
                    }
                }
            }
        }

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(c.surface)
                .border(1.dp, c.border)
                .padding(horizontal = 12.dp, vertical = 8.dp),
            verticalAlignment = Alignment.Bottom,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            OutlinedTextField(
                value = draft,
                onValueChange = { draft = it },
                enabled = state.isPaired,
                modifier = Modifier.weight(1f),
                placeholder = { Text(if (state.isPaired) "Ask to inspect or edit code" else "Pair a host first", color = c.textMuted) },
                maxLines = 4,
            )
            if (state.isBusy) {
                OutlinedButton(onClick = onStop, modifier = Modifier.heightIn(min = 48.dp)) {
                    Text("Stop", color = c.error)
                }
            } else {
                Button(
                    onClick = {
                        val t = draft
                        draft = ""
                        onSend(t)
                    },
                    enabled = state.isPaired && draft.isNotBlank(),
                    modifier = Modifier.heightIn(min = 48.dp),
                ) {
                    Text("Send")
                }
            }
        }
    }
}

@Composable
private fun ToolPartCard(part: DitchMessagePart) {
    val c = LocalDitchColors.current
    var expanded by remember { mutableStateOf(part.diff != null) }
    val statusColor = when (part.status) {
        "succeeded" -> c.success
        "denied", "failed" -> c.error
        else -> c.warning
    }
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .border(1.dp, c.border, RoundedCornerShape(4.dp))
            .background(c.panel, RoundedCornerShape(4.dp))
            .padding(8.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(part.toolName, color = c.textSecondary, fontSize = 12.sp, fontFamily = FontFamily.Monospace)
            TextButton(onClick = { expanded = !expanded }, modifier = Modifier.heightIn(min = 44.dp)) {
                Text("${part.status} ${if (expanded) "Hide" else "Show"}", color = statusColor, fontSize = 11.sp)
            }
        }
        if (expanded) {
            val content = part.diff ?: part.output.orEmpty()
            if (content.isNotEmpty()) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(c.canvas, RoundedCornerShape(4.dp))
                        .horizontalScroll(rememberScrollState())
                        .padding(8.dp),
                ) {
                    Text(content, color = c.textSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
                }
            }
        }
    }
}
