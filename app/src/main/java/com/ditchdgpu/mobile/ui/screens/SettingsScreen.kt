package com.ditchdgpu.mobile.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.ditchdgpu.mobile.BuildConfig
import com.ditchdgpu.mobile.data.ServerConnectionState
import com.ditchdgpu.mobile.ui.UiState
import com.ditchdgpu.mobile.ui.components.*
import com.ditchdgpu.mobile.ui.theme.LocalDitchColors

enum class SettingsRoute {
    Hub,
    Appearance,
    Themes,
    Language,
    Sessions,
    Connections,
    Models,
    Voice,
    Notifications,
    WhatsNew,
    Experimental,
    Developer,
}

@Composable
fun SettingsScreen(
    state: UiState,
    onBack: () -> Unit,
    onNavigate: (SettingsRoute) -> Unit,
) {
    val c = LocalDitchColors.current
    val (statusLabel, statusIcon, statusTint) = when (state.connectionState) {
        ServerConnectionState.Online -> Triple("Online", "check", c.success)
        ServerConnectionState.Reconnecting -> Triple("Reconnecting", "refresh", c.textPrimary)
        ServerConnectionState.Offline -> Triple("Offline", "cloud_off", c.error)
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(c.canvas)
            .navigationBarsPadding(),
    ) {
        MinimalTopBar(title = "Settings", navigationIcon = "back", onNavigationClick = onBack)

        Column(
            modifier = Modifier
                .weight(1f)
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(16.dp))
                    .background(c.surface)
                    .clickable { onNavigate(SettingsRoute.Connections) }
                    .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                if (state.connectionState == ServerConnectionState.Online) {
                    WaveformView(connectionState = state.connectionState, height = 38.dp)
                }
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        state.serverId,
                        color = c.textPrimary,
                        fontSize = 15.sp,
                        fontWeight = FontWeight.SemiBold,
                        fontFamily = FontFamily.Monospace,
                    )
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        UiIcon(name = statusIcon, tint = statusTint, size = 15.dp)
                        Text(statusLabel, color = statusTint, fontSize = 13.sp, fontWeight = FontWeight.Medium)
                    }
                }
                Text(
                    state.hostUrl.ifBlank { state.endpointHint },
                    color = c.textSecondary,
                    fontSize = 12.sp,
                    fontFamily = FontFamily.Monospace,
                )
            }

            GroupedCard {
                SettingRow("Appearance", leadingIcon = "palette", onClick = { onNavigate(SettingsRoute.Appearance) })
                HairlineDivider(startInset = 48.dp)
                SettingRow("Language", leadingIcon = "globe", onClick = { onNavigate(SettingsRoute.Language) })
                HairlineDivider(startInset = 48.dp)
                SettingRow("Sessions", leadingIcon = "inbox", onClick = { onNavigate(SettingsRoute.Sessions) })
                HairlineDivider(startInset = 48.dp)
                SettingRow("Connections", leadingIcon = "refresh", onClick = { onNavigate(SettingsRoute.Connections) })
                HairlineDivider(startInset = 48.dp)
                SettingRow("Models", leadingIcon = "sparkles", onClick = { onNavigate(SettingsRoute.Models) })
                HairlineDivider(startInset = 48.dp)
                SettingRow("Voice", leadingIcon = "wave", onClick = { onNavigate(SettingsRoute.Voice) })
                HairlineDivider(startInset = 48.dp)
                SettingRow("Notifications", leadingIcon = "bell", onClick = { onNavigate(SettingsRoute.Notifications) })
            }

            GroupedCard {
                SettingRow("What's New", leadingIcon = "sparkles", onClick = { onNavigate(SettingsRoute.WhatsNew) })
            }

            GroupedCard {
                SettingRow(
                    "Experimental",
                    leadingIcon = "flask",
                    trailingText = state.experimentalSummary,
                    onClick = { onNavigate(SettingsRoute.Experimental) },
                )
                HairlineDivider(startInset = 48.dp)
                SettingRow(
                    "Developer",
                    leadingIcon = "code",
                    trailingText = state.developerSummary,
                    onClick = { onNavigate(SettingsRoute.Developer) },
                )
            }

            Text(
                text = "Version ${BuildConfig.VERSION_NAME} (${BuildConfig.VERSION_CODE})",
                color = c.textMuted,
                fontSize = 12.sp,
                textAlign = TextAlign.Center,
                modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp),
            )
        }
    }
}
