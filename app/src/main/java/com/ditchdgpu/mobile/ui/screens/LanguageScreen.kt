package com.ditchdgpu.mobile.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.ditchdgpu.mobile.data.AppDefaults
import com.ditchdgpu.mobile.ui.UiState
import com.ditchdgpu.mobile.ui.components.*
import com.ditchdgpu.mobile.ui.theme.LocalDitchColors

@Composable
fun LanguageScreen(
    state: UiState,
    onBack: () -> Unit,
    onSelectLanguage: (String) -> Unit,
) {
    val c = LocalDitchColors.current
    var query by remember { mutableStateOf("") }
    val matching = AppDefaults.languages.filter {
        query.isBlank() || it.name.contains(query, ignoreCase = true) || it.nativeName.contains(query, ignoreCase = true)
    }
    val system = matching.firstOrNull { it.code == "system" }
    val suggested = matching.filter { it.suggested }
    val others = matching.filter { it.code != "system" && !it.suggested }.sortedBy { it.name }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(c.canvas)
            .navigationBarsPadding(),
    ) {
        MinimalTopBar(title = "Language", navigationIcon = "back", onNavigationClick = onBack)

        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            SearchPill(value = query, onValueChange = { query = it }, placeholder = "Search Languages")

            if (system != null) {
                GroupedCard {
                    SettingRow(
                        title = system.name,
                        subtitle = system.nativeName,
                        showChevron = false,
                        trailingContent = {
                            if (state.languageCode == system.code) {
                                UiIcon(name = "check", tint = c.accent, size = 19.dp)
                            }
                        },
                        onClick = { onSelectLanguage(system.code) },
                    )
                }
            }

            if (suggested.isNotEmpty()) {
                SectionHeader("Suggested")
                GroupedCard {
                    suggested.forEachIndexed { idx, lang ->
                        if (idx > 0) HairlineDivider()
                        SettingRow(
                            title = lang.name,
                            subtitle = lang.nativeName,
                            showChevron = false,
                            trailingContent = {
                                if (state.languageCode == lang.code) {
                                    UiIcon(name = "check", tint = c.accent, size = 19.dp)
                                }
                            },
                            onClick = { onSelectLanguage(lang.code) },
                        )
                    }
                }
            }

            if (others.isNotEmpty()) {
                SectionHeader("All Languages")
                GroupedCard {
                    others.forEachIndexed { idx, lang ->
                        if (idx > 0) HairlineDivider()
                        SettingRow(
                            title = lang.name,
                            subtitle = lang.nativeName,
                            showChevron = false,
                            trailingContent = {
                                if (state.languageCode == lang.code) {
                                    UiIcon(name = "check", tint = c.accent, size = 19.dp)
                                }
                            },
                            onClick = { onSelectLanguage(lang.code) },
                        )
                    }
                }
            }
        }
    }
}
