package com.ditchdgpu.mobile.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.ditchdgpu.mobile.ui.UiState
import com.ditchdgpu.mobile.ui.theme.LocalDitchColors

@Composable
fun ModelsScreen(
    state: UiState,
    onRefresh: () -> Unit,
    onSelect: (String) -> Unit,
    onOpenSettings: () -> Unit,
) {
    val c = LocalDitchColors.current
    LaunchedEffect(state.isPaired) {
        if (state.isPaired) onRefresh()
    }

    ScreenColumn {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            ScreenTitle("Models", "Select the active model served by your laptop.")
            if (state.isPaired) {
                OutlinedButton(onClick = onRefresh, modifier = Modifier.heightIn(min = 44.dp)) { Text("Refresh") }
            }
        }

        if (!state.isPaired) {
            EmptyState(
                "No host paired",
                "Pair with your laptop in Settings to inspect available models.",
                actionLabel = "Open Settings",
                onAction = onOpenSettings,
            )
            return@ScreenColumn
        }

        val catalog = state.models
        if (catalog == null) {
            Text("Loading model catalog from host...", color = c.textSecondary, fontSize = 13.sp)
        } else {
            StatusLine("Active: ${catalog.activeModel}", catalog.error == null)
            Text("Endpoint: ${catalog.endpoint}", color = c.textMuted, fontSize = 12.sp, fontFamily = FontFamily.Monospace)
            if (catalog.error != null) {
                EmptyState("Inference endpoint unreachable", catalog.error, actionLabel = "Retry", onAction = onRefresh)
            } else if (catalog.models.isEmpty()) {
                EmptyState("No models reported", "The configured endpoint returned an empty model list.")
            } else {
                catalog.models.forEach { modelId ->
                    val active = modelId == catalog.activeModel
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .border(1.dp, if (active) c.accent else c.border, RoundedCornerShape(6.dp))
                            .background(if (active) c.panel else c.surface, RoundedCornerShape(6.dp))
                            .clickable { onSelect(modelId) }
                            .padding(14.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(modelId, color = c.textPrimary, fontSize = 13.sp, fontFamily = FontFamily.Monospace)
                        if (active) Text("Selected", color = c.success, fontSize = 12.sp)
                    }
                }
            }
        }
    }
}
