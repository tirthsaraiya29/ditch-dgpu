package com.ditchdgpu.mobile.ui.screens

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
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import com.ditchdgpu.mobile.ui.UiState
import com.ditchdgpu.mobile.ui.components.*
import com.ditchdgpu.mobile.ui.theme.*

@Composable
fun AppearanceScreen(
    state: UiState,
    onBack: () -> Unit,
    onSelectMode: (ThemeMode) -> Unit,
    onOpenThemes: () -> Unit,
) {
    val c = LocalDitchColors.current
    val activeTheme = findSyntaxTheme(state.syntaxThemeId)

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(c.canvas)
            .navigationBarsPadding(),
    ) {
        MinimalTopBar(title = "Appearance", navigationIcon = "back", onNavigationClick = onBack)

        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            SectionHeader("Mode")
            SegmentedControl(
                options = ThemeMode.entries.map { it.label },
                selectedIndex = ThemeMode.entries.indexOf(state.themeMode),
                onSelect = { onSelectMode(ThemeMode.entries[it]) },
            )

            GroupedCard {
                SettingRow(
                    title = "Theme",
                    trailingContent = {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            SwatchDots(activeTheme.swatches)
                            Text(activeTheme.name, color = c.textSecondary, fontSize = 14.sp)
                            UiIcon(name = "chevron", tint = c.textMuted, size = 16.dp)
                        }
                    },
                    showChevron = false,
                    onClick = onOpenThemes,
                )
            }
        }
    }
}

@Composable
fun ThemesPickerScreen(
    state: UiState,
    onBack: () -> Unit,
    onSelectTheme: (String) -> Unit,
) {
    val c = LocalDitchColors.current
    val clipboard = LocalClipboardManager.current
    var query by remember { mutableStateOf("") }
    var copied by remember { mutableStateOf(false) }
    val preview = findSyntaxTheme(state.syntaxThemeId)
    val previewSnippet = """
        data class SessionSummary(
            val id: String,
            val title: String = "New Session",
            val count: Int = 3,
        )
    """.trimIndent()
    LaunchedEffect(copied) {
        if (copied) {
            delay(2000)
            copied = false
        }
    }
    val filtered = AvailableSyntaxThemes.filter {
        query.isBlank() || it.name.contains(query, ignoreCase = true)
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(c.canvas)
            .navigationBarsPadding(),
    ) {
        MinimalTopBar(title = "Themes", navigationIcon = "back", onNavigationClick = onBack)

        // Upper Half: Live Preview
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .weight(0.48f)
                .padding(horizontal = 16.dp, vertical = 4.dp)
                .clip(RoundedCornerShape(18.dp))
                .background(preview.previewBg)
                .border(1.dp, c.border, RoundedCornerShape(18.dp))
                .verticalScroll(rememberScrollState())
                .padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(14.dp))
                        .background(preview.previewBubble)
                        .padding(horizontal = 12.dp, vertical = 8.dp),
                ) {
                    Text(
                        "Add a summary data class for sessions.",
                        color = preview.previewText,
                        fontSize = 12.sp,
                    )
                }
            }

            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text("Plan", color = preview.previewText, fontSize = 13.sp, fontWeight = FontWeight.Bold)
                Text(
                    buildAnnotatedString {
                        append("1. Define the model in ")
                        withStyle(SpanStyle(background = preview.inlineCodeBg, color = preview.inlineCodeText, fontFamily = FontFamily.Monospace)) {
                            append(" Models.kt ")
                        }
                        append("\n2. Keep equality checks minimal and deterministic.")
                    },
                    color = preview.previewText,
                    fontSize = 12.sp,
                    lineHeight = 18.sp,
                )
            }

            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(12.dp))
                    .background(preview.previewCard)
                    .padding(10.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text("kotlin", color = preview.previewMuted, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
                    Row(
                        modifier = Modifier
                            .clip(RoundedCornerShape(6.dp))
                            .clickable {
                                clipboard.setText(AnnotatedString(previewSnippet))
                                copied = true
                            }
                            .padding(horizontal = 6.dp, vertical = 2.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        UiIcon(name = if (copied) "check" else "copy", tint = preview.previewMuted, size = 13.dp)
                        Text(if (copied) "Copied" else "Copy", color = preview.previewMuted, fontSize = 11.sp)
                    }
                }
                Text(
                    buildAnnotatedString {
                        withStyle(SpanStyle(color = preview.keyword)) { append("data class ") }
                        withStyle(SpanStyle(color = preview.type)) { append("SessionSummary") }
                        append("(\n")
                        append("    ")
                        withStyle(SpanStyle(color = preview.keyword)) { append("val ") }
                        withStyle(SpanStyle(color = preview.property)) { append("id") }
                        append(": ")
                        withStyle(SpanStyle(color = preview.type)) { append("String") }
                        append(",\n")
                        append("    ")
                        withStyle(SpanStyle(color = preview.keyword)) { append("val ") }
                        withStyle(SpanStyle(color = preview.property)) { append("title") }
                        append(": ")
                        withStyle(SpanStyle(color = preview.type)) { append("String") }
                        append(" = ")
                        withStyle(SpanStyle(color = preview.string)) { append("\"New Session\"") }
                        append(",\n")
                        append("    ")
                        withStyle(SpanStyle(color = preview.keyword)) { append("val ") }
                        withStyle(SpanStyle(color = preview.property)) { append("count") }
                        append(": ")
                        withStyle(SpanStyle(color = preview.type)) { append("Int") }
                        append(" = ")
                        withStyle(SpanStyle(color = preview.number)) { append("3") }
                        append(",\n)")
                    },
                    fontFamily = FontFamily.Monospace,
                    fontSize = 11.sp,
                    lineHeight = 16.sp,
                    color = preview.previewText,
                    modifier = Modifier.horizontalScroll(rememberScrollState()),
                )
            }
        }

        // Lower Half: Picker Sheet
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .weight(0.52f)
                .padding(top = 10.dp)
                .clip(RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp))
                .background(c.surface)
                .padding(horizontal = 16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            SheetHandle()
            SearchPill(value = query, onValueChange = { query = it }, placeholder = "Search Themes")
            LazyColumn(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(4.dp),
                contentPadding = PaddingValues(bottom = 12.dp),
            ) {
                items(filtered, key = { it.id }) { theme ->
                    val selected = theme.id == state.syntaxThemeId
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(min = 50.dp)
                            .clip(RoundedCornerShape(12.dp))
                            .background(if (selected) c.panel else Color.Transparent)
                            .clickable { onSelectTheme(theme.id) }
                            .padding(horizontal = 12.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        SwatchDots(theme.swatches)
                        Text(
                            theme.name,
                            color = c.textPrimary,
                            fontSize = 15.sp,
                            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
                            modifier = Modifier.weight(1f),
                        )
                        Box(
                            modifier = Modifier
                                .size(20.dp)
                                .clip(CircleShape)
                                .border(
                                    width = if (selected) 6.dp else 1.5.dp,
                                    color = if (selected) c.accent else c.textMuted,
                                    shape = CircleShape,
                                ),
                        )
                    }
                }
            }
        }
    }
}
