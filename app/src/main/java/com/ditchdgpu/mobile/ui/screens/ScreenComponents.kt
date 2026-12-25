package com.ditchdgpu.mobile.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.ditchdgpu.mobile.ui.theme.LocalDitchColors

@Composable
fun ScreenColumn(content: @Composable ColumnScope.() -> Unit) {
    val c = LocalDitchColors.current
    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(c.canvas)
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
        content = content,
    )
}

@Composable
fun ScreenTitle(title: String, subtitle: String) {
    val c = LocalDitchColors.current
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Text(title, color = c.textPrimary, fontSize = 20.sp, fontWeight = FontWeight.SemiBold)
        Text(subtitle, color = c.textSecondary, fontSize = 13.sp)
    }
}

@Composable
fun StatusLine(label: String, ok: Boolean) {
    val c = LocalDitchColors.current
    val tint = if (ok) c.success else c.warning
    Text(
        text = label,
        color = tint,
        fontSize = 12.sp,
        fontFamily = FontFamily.Monospace,
        modifier = Modifier
            .border(1.dp, c.border, RoundedCornerShape(4.dp))
            .background(c.surface, RoundedCornerShape(4.dp))
            .padding(horizontal = 8.dp, vertical = 4.dp),
    )
}

@Composable
fun EmptyState(title: String, body: String, actionLabel: String? = null, onAction: (() -> Unit)? = null) {
    val c = LocalDitchColors.current
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .border(1.dp, c.border, RoundedCornerShape(6.dp))
            .background(c.surface, RoundedCornerShape(6.dp))
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(title, color = c.textPrimary, fontSize = 15.sp, fontWeight = FontWeight.Medium)
        Text(body, color = c.textSecondary, fontSize = 13.sp)
        if (actionLabel != null && onAction != null) {
            Button(onClick = onAction, modifier = Modifier.heightIn(min = 48.dp)) {
                Text(actionLabel)
            }
        }
    }
}

@Composable
fun ErrorBanner(message: String, onDismiss: () -> Unit) {
    val c = LocalDitchColors.current
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .border(1.dp, c.error, RoundedCornerShape(6.dp))
            .background(c.surface, RoundedCornerShape(6.dp))
            .padding(12.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(message, color = c.error, fontSize = 12.sp, modifier = Modifier.weight(1f))
        OutlinedButton(onClick = onDismiss, modifier = Modifier.heightIn(min = 44.dp)) {
            Text("Dismiss")
        }
    }
}
