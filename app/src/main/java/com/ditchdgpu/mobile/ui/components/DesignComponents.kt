package com.ditchdgpu.mobile.ui.components

import androidx.compose.animation.core.*
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.ditchdgpu.mobile.data.ServerConnectionState
import com.ditchdgpu.mobile.ui.theme.LocalDitchColors
import kotlin.math.sin

@Composable
fun MinimalTopBar(
    title: String,
    subtitle: String? = null,
    navigationIcon: String = "back",
    onNavigationClick: () -> Unit,
    trailing: (@Composable RowScope.() -> Unit)? = null,
) {
    val c = LocalDitchColors.current
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .background(c.canvas)
            .statusBarsPadding()
            .padding(horizontal = 8.dp, vertical = 6.dp)
            .heightIn(min = 48.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .size(48.dp)
                .clip(CircleShape)
                .clickable(onClick = onNavigationClick),
            contentAlignment = Alignment.Center,
        ) {
            UiIcon(name = navigationIcon, tint = c.textPrimary, size = 22.dp)
        }
        Column(
            modifier = Modifier.weight(1f).padding(horizontal = 4.dp),
            verticalArrangement = Arrangement.Center,
        ) {
            Text(
                text = title,
                color = c.textPrimary,
                fontSize = 17.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            if (!subtitle.isNullOrBlank()) {
                Text(
                    text = subtitle,
                    color = c.textSecondary,
                    fontSize = 12.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        if (trailing != null) {
            Row(verticalAlignment = Alignment.CenterVertically, content = trailing)
        }
    }
}

@Composable
fun SectionHeader(text: String) {
    val c = LocalDitchColors.current
    Text(
        text = text,
        color = c.textSecondary,
        fontSize = 12.sp,
        fontWeight = FontWeight.Medium,
        modifier = Modifier.padding(start = 4.dp, top = 8.dp, bottom = 2.dp),
    )
}

@Composable
fun HelperText(text: String) {
    val c = LocalDitchColors.current
    Text(
        text = text,
        color = c.textSecondary,
        fontSize = 12.sp,
        lineHeight = 16.sp,
        modifier = Modifier.padding(horizontal = 6.dp),
    )
}

@Composable
fun GroupedCard(
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    val c = LocalDitchColors.current
    Column(
        modifier = modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(16.dp))
            .background(c.surface),
        content = content,
    )
}

@Composable
fun HairlineDivider(startInset: Dp = 16.dp) {
    val c = LocalDitchColors.current
    HorizontalDivider(
        modifier = Modifier.padding(start = startInset),
        thickness = 0.75.dp,
        color = c.border,
    )
}

@Composable
fun SettingRow(
    title: String,
    subtitle: String? = null,
    leadingIcon: String? = null,
    leadingTint: Color? = null,
    trailingText: String? = null,
    showChevron: Boolean = true,
    leadingContent: (@Composable () -> Unit)? = null,
    trailingContent: (@Composable () -> Unit)? = null,
    onClick: () -> Unit,
) {
    val c = LocalDitchColors.current
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 52.dp)
            .clickable(onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        if (leadingContent != null) {
            leadingContent()
        } else if (leadingIcon != null) {
            UiIcon(name = leadingIcon, tint = leadingTint ?: c.textSecondary, size = 20.dp)
        }
        Column(modifier = Modifier.weight(1f)) {
            Text(title, color = c.textPrimary, fontSize = 15.sp, fontWeight = FontWeight.Normal)
            if (!subtitle.isNullOrBlank()) {
                Text(subtitle, color = c.textSecondary, fontSize = 12.sp)
            }
        }
        if (trailingText != null) {
            Text(trailingText, color = c.textSecondary, fontSize = 14.sp)
        }
        if (trailingContent != null) {
            trailingContent()
        } else if (showChevron) {
            UiIcon(name = "chevron", tint = c.textMuted, size = 16.dp)
        }
    }
}

@Composable
fun ToggleRow(
    title: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
    subtitle: String? = null,
    leadingIcon: String? = null,
    enabled: Boolean = true,
) {
    val c = LocalDitchColors.current
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 52.dp)
            .clickable(enabled = enabled) { onCheckedChange(!checked) }
            .padding(horizontal = 16.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        if (leadingIcon != null) {
            UiIcon(name = leadingIcon, tint = c.textSecondary, size = 20.dp)
        }
        Column(modifier = Modifier.weight(1f)) {
            Text(title, color = if (enabled) c.textPrimary else c.textMuted, fontSize = 15.sp)
            if (!subtitle.isNullOrBlank()) {
                Text(subtitle, color = c.textSecondary, fontSize = 12.sp)
            }
        }
        Switch(
            checked = checked,
            onCheckedChange = onCheckedChange,
            enabled = enabled,
            colors = SwitchDefaults.colors(
                checkedThumbColor = Color.White,
                checkedTrackColor = c.accent,
                uncheckedThumbColor = c.textSecondary,
                uncheckedTrackColor = c.panel,
                uncheckedBorderColor = c.border,
            ),
        )
    }
}

@Composable
fun SegmentedControl(
    options: List<String>,
    selectedIndex: Int,
    onSelect: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    val c = LocalDitchColors.current
    Row(
        modifier = modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(c.panel)
            .padding(4.dp),
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        options.forEachIndexed { index, label ->
            val selected = index == selectedIndex
            Box(
                modifier = Modifier
                    .weight(1f)
                    .heightIn(min = 40.dp)
                    .clip(RoundedCornerShape(9.dp))
                    .background(if (selected) c.elevated else Color.Transparent)
                    .clickable { onSelect(index) },
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = label,
                    color = if (selected) c.textPrimary else c.textSecondary,
                    fontSize = 13.sp,
                    fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
                    maxLines = 1,
                )
            }
        }
    }
}

@Composable
fun SearchPill(
    value: String,
    onValueChange: (String) -> Unit,
    placeholder: String,
    modifier: Modifier = Modifier,
) {
    val c = LocalDitchColors.current
    Row(
        modifier = modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .clip(RoundedCornerShape(24.dp))
            .background(c.panel)
            .border(1.dp, c.border, RoundedCornerShape(24.dp))
            .padding(horizontal = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        UiIcon(name = "search", tint = c.textMuted, size = 18.dp)
        Box(modifier = Modifier.weight(1f)) {
            if (value.isEmpty()) {
                Text(placeholder, color = c.textMuted, fontSize = 15.sp)
            }
            BasicTextField(
                value = value,
                onValueChange = onValueChange,
                singleLine = true,
                textStyle = TextStyle(color = c.textPrimary, fontSize = 15.sp),
                cursorBrush = SolidColor(c.accent),
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}

@Composable
fun SheetHandle() {
    val c = LocalDitchColors.current
    Box(
        modifier = Modifier.fillMaxWidth().padding(vertical = 10.dp),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            modifier = Modifier
                .width(38.dp)
                .height(4.dp)
                .clip(RoundedCornerShape(2.dp))
                .background(c.textMuted.copy(alpha = 0.55f)),
        )
    }
}

@Composable
fun SwatchDots(colors: List<Color>, modifier: Modifier = Modifier) {
    Row(modifier = modifier, horizontalArrangement = Arrangement.spacedBy((-6).dp)) {
        colors.take(3).forEach { color ->
            Box(
                modifier = Modifier
                    .size(16.dp)
                    .clip(CircleShape)
                    .background(color)
                    .border(1.5.dp, LocalDitchColors.current.surface, CircleShape),
            )
        }
    }
}

@Composable
fun BadgeIcon(icon: String, color: Color, size: Dp = 36.dp) {
    Box(
        modifier = Modifier
            .size(size)
            .clip(RoundedCornerShape(10.dp))
            .background(color.copy(alpha = 0.18f)),
        contentAlignment = Alignment.Center,
    ) {
        UiIcon(name = icon, tint = color, size = size * 0.55f)
    }
}

@Composable
fun WaveformView(
    connectionState: ServerConnectionState,
    modifier: Modifier = Modifier,
    height: Dp = 36.dp,
) {
    val c = LocalDitchColors.current
    val infinite = rememberInfiniteTransition(label = "waveform")
    val phase by infinite.animateFloat(
        initialValue = 0f,
        targetValue = (Math.PI * 2).toFloat(),
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 1800, easing = LinearEasing),
            repeatMode = RepeatMode.Restart,
        ),
        label = "wavePhase",
    )
    val dotColor = when (connectionState) {
        ServerConnectionState.Online -> c.success
        ServerConnectionState.Reconnecting -> c.textPrimary
        ServerConnectionState.Offline -> c.error
    }

    Canvas(modifier = modifier.fillMaxWidth().height(height)) {
        val count = 42
        val stepX = size.width / (count - 1).coerceAtLeast(1)
        val centerY = size.height / 2f
        val maxAmp = size.height * 0.36f
        for (i in 0 until count) {
            val t = i.toFloat() / (count - 1).coerceAtLeast(1)
            val env = sin(t * Math.PI).toFloat()
            val yOffset = when (connectionState) {
                ServerConnectionState.Offline -> 0f
                ServerConnectionState.Online -> sin(t * 10f + phase * 0.6f) * maxAmp * 0.42f * env
                ServerConnectionState.Reconnecting -> sin(t * 14f + phase * 2f) * maxAmp * env
            }
            val radius = if (connectionState == ServerConnectionState.Offline) 2.2.dp.toPx() else (2.2.dp.toPx() + env * 1.1.dp.toPx())
            drawCircle(
                color = dotColor.copy(alpha = if (connectionState == ServerConnectionState.Reconnecting) 0.45f + 0.55f * env else 0.9f),
                radius = radius,
                center = Offset(i * stepX, centerY + yOffset),
            )
        }
    }
}

@Composable
fun ConnectionBannerPill(
    serverId: String,
    connectionState: ServerConnectionState,
    onClick: () -> Unit,
) {
    val c = LocalDitchColors.current
    val (icon, text, color) = when (connectionState) {
        ServerConnectionState.Reconnecting -> Triple("refresh", "Reconnecting to $serverId...", c.textPrimary)
        ServerConnectionState.Offline -> Triple("cloud_off", "Offline · $serverId", c.error)
        ServerConnectionState.Online -> Triple("check", "Connected to $serverId", c.success)
    }
    Row(
        modifier = Modifier
            .clip(RoundedCornerShape(20.dp))
            .background(c.surface)
            .border(1.dp, c.border, RoundedCornerShape(20.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        UiIcon(name = icon, tint = color, size = 15.dp)
        Text(text = text, color = color, fontSize = 12.sp, fontFamily = FontFamily.Monospace)
    }
}
