package com.ditchdgpu.mobile.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.ditchdgpu.mobile.data.VerbosityLevel
import com.ditchdgpu.mobile.ui.UiState
import com.ditchdgpu.mobile.ui.components.*
import com.ditchdgpu.mobile.ui.theme.LocalDitchColors

@Composable
fun SessionsSettingsScreen(
    state: UiState,
    onBack: () -> Unit,
    onToggle: (String, Boolean) -> Unit,
    onSelectVerbosity: (VerbosityLevel) -> Unit,
    onSelectGroupBy: (String) -> Unit,
    onSelectDefaultProject: (String) -> Unit,
) {
    val c = LocalDitchColors.current
    var showGroupMenu by remember { mutableStateOf(false) }
    var showProjectMenu by remember { mutableStateOf(false) }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(c.canvas)
            .navigationBarsPadding(),
    ) {
        MinimalTopBar(title = "Sessions", navigationIcon = "back", onNavigationClick = onBack)

        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            SectionHeader("Composer")
            GroupedCard {
                ToggleRow("Return Key Sends", state.returnKeySends, { onToggle("returnKeySends", it) })
                HairlineDivider()
                ToggleRow("Agent Selection", state.agentSelection, { onToggle("agentSelection", it) })
                HairlineDivider()
                ToggleRow("Dictation", state.dictation, { onToggle("dictation", it) })
            }

            SectionHeader("Transcript")
            Text("Verbosity", color = c.textPrimary, fontSize = 14.sp, modifier = Modifier.padding(start = 4.dp))
            SegmentedControl(
                options = VerbosityLevel.entries.map { it.label },
                selectedIndex = VerbosityLevel.entries.indexOf(state.verbosity),
                onSelect = { onSelectVerbosity(VerbosityLevel.entries[it]) },
            )
            HelperText(state.verbosity.helper)
            GroupedCard {
                ToggleRow("Show Thinking", state.showThinking, { onToggle("showThinking", it) })
            }

            SectionHeader("Session List")
            GroupedCard {
                Box {
                    SettingRow(
                        title = "Group By",
                        trailingText = "${state.groupBy} ▾",
                        showChevron = false,
                        onClick = { showGroupMenu = true },
                    )
                    DropdownMenu(
                        expanded = showGroupMenu,
                        onDismissRequest = { showGroupMenu = false },
                        containerColor = c.elevated,
                    ) {
                        listOf("None", "Project", "Date").forEach { option ->
                            DropdownMenuItem(
                                text = { Text(option, color = c.textPrimary) },
                                onClick = { onSelectGroupBy(option); showGroupMenu = false },
                            )
                        }
                    }
                }
                HairlineDivider()
                ToggleRow("Open Sessions", state.openSessionsPinned, { onToggle("openSessionsPinned", it) })
            }
            HelperText("Open Sessions keeps the sessions you open at the top of the list until you close them.")

            SectionHeader("New Sessions")
            GroupedCard {
                Box {
                    SettingRow(
                        title = "Default Project",
                        trailingText = "${state.selectedProject.ifBlank { "None" }} ▾",
                        showChevron = false,
                        onClick = { showProjectMenu = true },
                    )
                    DropdownMenu(
                        expanded = showProjectMenu,
                        onDismissRequest = { showProjectMenu = false },
                        containerColor = c.elevated,
                    ) {
                        DropdownMenuItem(
                            text = { Text("None", color = c.textPrimary) },
                            onClick = { onSelectDefaultProject(""); showProjectMenu = false },
                        )
                        state.projects.forEach { proj ->
                            DropdownMenuItem(
                                text = { Text(proj.name, color = c.textPrimary) },
                                onClick = { onSelectDefaultProject(proj.name); showProjectMenu = false },
                            )
                        }
                    }
                }
            }
        }
    }
}
