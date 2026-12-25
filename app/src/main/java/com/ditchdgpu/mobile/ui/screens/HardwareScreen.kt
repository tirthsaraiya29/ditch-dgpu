package com.ditchdgpu.mobile.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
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
fun HardwareScreen(
    state: UiState,
    onRefresh: () -> Unit,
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
            ScreenTitle("Hardware", "Real host telemetry from the paired laptop.")
            if (state.isPaired) {
                OutlinedButton(onClick = onRefresh, modifier = Modifier.heightIn(min = 44.dp)) { Text("Refresh") }
            }
        }

        if (!state.isPaired) {
            EmptyState(
                "No host paired",
                "Pair with your laptop in Settings to inspect real host resource metrics.",
                actionLabel = "Open Settings",
                onAction = onOpenSettings,
            )
            return@ScreenColumn
        }

        val snap = state.telemetry
        if (snap == null) {
            Text("Loading telemetry from host...", color = c.textSecondary, fontSize = 13.sp)
        } else {
            MetricRow("CPU", snap.cpuUsagePercent?.let { "%.1f%% (%d cores)".format(it, snap.cpuCores) } ?: "Unavailable")
            MetricRow("Memory", "${snap.memoryUsedMib} / ${snap.memoryTotalMib} MiB")
            MetricRow("Battery", snap.batteryPercent?.let { "$it%${if (snap.onAcPower == true) " (AC)" else ""}" } ?: "Unavailable")
            MetricRow("Thermal", snap.maxTempCelsius?.let { "%.1f C".format(it) } ?: "Unavailable")
            MetricRow("Inference", if (snap.inferenceReachable) "Reachable" else "Unreachable")
            MetricRow("Endpoint", snap.inferenceEndpoint)
            snap.activeModel?.let { MetricRow("Model", it) }
        }
    }
}

@Composable
private fun MetricRow(label: String, value: String) {
    val c = LocalDitchColors.current
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .border(1.dp, c.border, RoundedCornerShape(6.dp))
            .background(c.surface, RoundedCornerShape(6.dp))
            .padding(14.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(label, color = c.textSecondary, fontSize = 13.sp)
        Text(value, color = c.textPrimary, fontSize = 13.sp, fontFamily = FontFamily.Monospace)
    }
}
