package com.ditchdgpu.mobile.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.ditchdgpu.mobile.ui.UiState
import com.ditchdgpu.mobile.ui.theme.LocalDitchColors

@Composable
fun SessionsScreen(
    state: UiState,
    onSelect: (String) -> Unit,
    onCreate: () -> Unit,
    onDelete: (String) -> Unit,
    onRefresh: () -> Unit,
    onOpenSettings: () -> Unit,
) {
    val c = LocalDitchColors.current
    var query by remember { mutableStateOf("") }
    val filtered = state.sessions.filter { query.isBlank() || it.title.contains(query, ignoreCase = true) }

    ScreenColumn {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            ScreenTitle("Sessions", "Persisted sessions on the paired laptop host.")
            if (state.isPaired) {
                Button(onClick = onCreate, modifier = Modifier.heightIn(min = 48.dp)) { Text("New") }
            }
        }

        if (!state.isPaired) {
            EmptyState(
                "No host paired",
                "Pair with your laptop in Settings to view and control sessions.",
                actionLabel = "Open Settings",
                onAction = onOpenSettings,
            )
            return@ScreenColumn
        }

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            OutlinedTextField(
                value = query,
                onValueChange = { query = it },
                placeholder = { Text("Search sessions", color = c.textMuted) },
                singleLine = true,
                modifier = Modifier.weight(1f),
            )
            OutlinedButton(onClick = onRefresh, modifier = Modifier.heightIn(min = 48.dp)) { Text("Refresh") }
        }

        if (state.isLoading) {
            Text("Loading sessions...", color = c.textSecondary, fontSize = 13.sp)
        } else if (filtered.isEmpty()) {
            EmptyState("No sessions found", "Create a new session to begin.", actionLabel = "New session", onAction = onCreate)
        } else {
            filtered.forEach { s ->
                val isActive = state.activeSession?.id == s.id
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .border(1.dp, if (isActive) c.accent else c.border, RoundedCornerShape(6.dp))
                        .background(if (isActive) c.panel else c.surface, RoundedCornerShape(6.dp))
                        .clickable { onSelect(s.id) }
                        .padding(12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(s.title, color = c.textPrimary, fontSize = 14.sp, fontWeight = if (isActive) FontWeight.SemiBold else FontWeight.Normal)
                        Text("${s.agentMode} · ${s.messages.size} messages", color = c.textMuted, fontSize = 12.sp)
                    }
                    TextButton(onClick = { onDelete(s.id) }, modifier = Modifier.heightIn(min = 44.dp)) {
                        Text("Delete", color = c.error, fontSize = 12.sp)
                    }
                }
            }
        }
    }
}
