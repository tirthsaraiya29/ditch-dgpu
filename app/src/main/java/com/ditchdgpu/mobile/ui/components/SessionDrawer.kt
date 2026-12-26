package com.ditchdgpu.mobile.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.ditchdgpu.mobile.data.DitchSession
import com.ditchdgpu.mobile.ui.theme.LocalDitchColors

@Composable
fun SessionDrawerContent(
    serverId: String,
    sessions: List<DitchSession>,
    activeSessionId: String?,
    openSessionIds: Set<String> = emptySet(),
    groupBy: String = "None",
    openSessionsPinned: Boolean = true,
    showListOptions: Boolean = true,
    inboxSidebar: Boolean = true,
    onSelectSession: (DitchSession) -> Unit,
    onNewSession: () -> Unit,
    onOpenSettings: () -> Unit,
) {
    val c = LocalDitchColors.current
    val sorted = if (openSessionsPinned) {
        val (pinned, rest) = sessions.partition { openSessionIds.contains(it.id) || it.id == activeSessionId }
        pinned + rest
    } else {
        sessions
    }
    val grouped: List<Pair<String?, List<DitchSession>>> = when (groupBy) {
        "Project" -> sorted.groupBy { it.project.ifBlank { "Workspace" } }.entries.map { it.key to it.value }
        "Date" -> sorted.groupBy { it.relativeTime.ifBlank { "Recent" } }.entries.map { it.key to it.value }
        else -> listOf(null to sorted)
    }
    Column(
        modifier = Modifier
            .fillMaxHeight()
            .fillMaxWidth(0.85f)
            .background(c.canvas)
            .statusBarsPadding()
            .navigationBarsPadding(),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = 18.dp, end = 14.dp, top = 12.dp, bottom = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(
                text = serverId,
                color = c.textPrimary,
                fontSize = 16.sp,
                fontWeight = FontWeight.Bold,
                fontFamily = FontFamily.Monospace,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Box(
                modifier = Modifier
                    .size(44.dp)
                    .clip(CircleShape)
                    .background(c.surface)
                    .clickable(onClick = onNewSession),
                contentAlignment = Alignment.Center,
            ) {
                UiIcon(name = "plus", tint = c.textPrimary, size = 20.dp)
            }
        }

        HorizontalDivider(thickness = 0.75.dp, color = c.border)

        if (showListOptions) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 6.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = if (inboxSidebar) "Inbox (${sorted.size})" else "Sessions (${sorted.size})",
                    color = c.textMuted,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.SemiBold,
                )
                if (groupBy != "None") {
                    Text(
                        text = "Grouped by $groupBy",
                        color = c.textMuted,
                        fontSize = 11.sp,
                    )
                }
            }
        }

        LazyColumn(
            modifier = Modifier.weight(1f).fillMaxWidth(),
            contentPadding = PaddingValues(horizontal = 10.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            grouped.forEach { (heading, groupSessions) ->
                if (heading != null) {
                    item(key = "hdr-$heading") {
                        Text(
                            text = heading,
                            color = c.textMuted,
                            fontSize = 11.sp,
                            fontWeight = FontWeight.SemiBold,
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp),
                        )
                    }
                }
                items(groupSessions, key = { it.id }) { session ->
                val isSelected = session.id == activeSessionId
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(12.dp))
                        .background(if (isSelected) c.surface else c.canvas)
                        .clickable { onSelectSession(session) }
                        .padding(horizontal = 12.dp, vertical = 10.dp),
                    verticalArrangement = Arrangement.spacedBy(2.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = session.title,
                            color = c.textPrimary,
                            fontSize = 15.sp,
                            fontWeight = FontWeight.SemiBold,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f).padding(end = 8.dp),
                        )
                        Text(
                            text = session.relativeTime,
                            color = c.textMuted,
                            fontSize = 12.sp,
                        )
                    }
                    Text(
                        text = session.project,
                        color = c.textSecondary,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Medium,
                        maxLines = 1,
                    )
                    if (session.preview.isNotBlank()) {
                        Text(
                            text = session.preview,
                            color = c.textMuted,
                            fontSize = 13.sp,
                            lineHeight = 17.sp,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
                }
            }
        }

        HorizontalDivider(thickness = 0.75.dp, color = c.border)

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 14.dp, vertical = 12.dp),
            horizontalArrangement = Arrangement.spacedBy(10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Row(
                modifier = Modifier
                    .weight(1f)
                    .height(48.dp)
                    .clip(RoundedCornerShape(24.dp))
                    .background(c.surface)
                    .clickable(onClick = onNewSession)
                    .padding(horizontal = 18.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.Center,
            ) {
                UiIcon(name = "compose", tint = c.textPrimary, size = 18.dp)
                Spacer(Modifier.width(8.dp))
                Text("New Session", color = c.textPrimary, fontSize = 15.sp, fontWeight = FontWeight.Medium)
            }
            Box(
                modifier = Modifier
                    .size(48.dp)
                    .clip(RoundedCornerShape(14.dp))
                    .background(c.surface)
                    .clickable(onClick = onOpenSettings),
                contentAlignment = Alignment.Center,
            ) {
                UiIcon(name = "gear", tint = c.textPrimary, size = 21.dp)
            }
        }
    }
}
