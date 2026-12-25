package com.ditchdgpu.mobile.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isCtrlPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.navigation.NavDestination.Companion.hierarchy
import androidx.navigation.NavGraph.Companion.findStartDestination
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import com.ditchdgpu.mobile.ui.screens.ChatScreen
import com.ditchdgpu.mobile.ui.screens.HardwareScreen
import com.ditchdgpu.mobile.ui.screens.ModelsScreen
import com.ditchdgpu.mobile.ui.screens.SessionsScreen
import com.ditchdgpu.mobile.ui.screens.SettingsScreen
import com.ditchdgpu.mobile.ui.theme.Accent
import com.ditchdgpu.mobile.ui.theme.BorderSubtle
import com.ditchdgpu.mobile.ui.theme.Canvas
import com.ditchdgpu.mobile.ui.theme.SurfaceElevated
import com.ditchdgpu.mobile.ui.theme.SurfacePrimary
import com.ditchdgpu.mobile.ui.theme.TextMuted
import com.ditchdgpu.mobile.ui.theme.TextPrimary
import com.ditchdgpu.mobile.ui.theme.TextSecondary

private data class Destination(val route: String, val label: String, val glyph: String)
private val destinations = listOf(
    Destination("chat", "CHAT", "⌁"),
    Destination("sessions", "SESSIONS", "≡"),
    Destination("models", "MODELS", "◇"),
    Destination("hardware", "HARDWARE", "▥"),
    Destination("settings", "SETTINGS", "⚙")
)

@Composable
fun DitchApp() {
    val navController = rememberNavController()
    val backStackEntry by navController.currentBackStackEntryAsState()
    val currentDestination = backStackEntry?.destination
    var showPalette by remember { mutableStateOf(false) }
    var commandQuery by remember { mutableStateOf("") }

    fun navigateTo(route: String) {
        navController.navigate(route) {
            popUpTo(navController.graph.findStartDestination().id) { saveState = true }
            launchSingleTop = true
            restoreState = true
        }
        showPalette = false
        commandQuery = ""
    }

    Scaffold(
        modifier = Modifier.fillMaxSize().onPreviewKeyEvent { event ->
            if (event.type == KeyEventType.KeyDown && event.isCtrlPressed && event.key == Key.K) {
                showPalette = true
                true
            } else false
        },
        containerColor = Canvas,
        topBar = {
            Column(modifier = Modifier.windowInsetsPadding(WindowInsets.statusBars)) {
                Row(
                    modifier = Modifier.fillMaxWidth().background(SurfacePrimary)
                        .padding(horizontal = 20.dp, vertical = 16.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text("d.", color = Accent, fontSize = 25.sp, fontWeight = FontWeight.Bold,
                            fontFamily = FontFamily.Monospace)
                        Text("DITCH dGPU", color = TextPrimary, fontSize = 13.sp,
                            fontWeight = FontWeight.SemiBold, letterSpacing = 1.4.sp)
                    }
                    Text(
                        "CTRL K",
                        modifier = Modifier.clickable(role = Role.Button) { showPalette = true }
                            .padding(8.dp),
                        color = TextMuted,
                        fontSize = 10.sp,
                        fontFamily = FontFamily.Monospace
                    )
                }
                HorizontalDivider(color = BorderSubtle, thickness = 1.dp)
            }
        },
        bottomBar = {
            Column {
                HorizontalDivider(color = BorderSubtle, thickness = 1.dp)
                NavigationBar(containerColor = SurfacePrimary, contentColor = TextPrimary,
                    tonalElevation = 0.dp) {
                    destinations.forEach { destination ->
                        val selected = currentDestination?.hierarchy?.any {
                            it.route == destination.route
                        } == true
                        NavigationBarItem(
                            selected = selected,
                            onClick = { navigateTo(destination.route) },
                            icon = {
                                Text(destination.glyph, fontSize = 17.sp,
                                    fontFamily = FontFamily.Monospace,
                                    color = if (selected) Accent else TextMuted)
                            },
                            label = {
                                Text(destination.label, fontSize = 8.sp, letterSpacing = 0.45.sp,
                                    fontFamily = FontFamily.Monospace, maxLines = 1)
                            },
                            alwaysShowLabel = true,
                            colors = NavigationBarItemDefaults.colors(
                                selectedIconColor = Accent,
                                selectedTextColor = TextPrimary,
                                unselectedIconColor = TextMuted,
                                unselectedTextColor = TextMuted,
                                indicatorColor = Color(0xFF252525)
                            )
                        )
                    }
                }
            }
        }
    ) { innerPadding ->
        NavHost(
            navController = navController,
            startDestination = "chat",
            modifier = Modifier.fillMaxSize().padding(innerPadding)
        ) {
            composable("chat") { ChatScreen() }
            composable("sessions") { SessionsScreen() }
            composable("models") { ModelsScreen() }
            composable("hardware") { HardwareScreen() }
            composable("settings") { SettingsScreen() }
        }
    }

    if (showPalette) {
        val filtered = destinations.filter {
            it.label.contains(commandQuery, ignoreCase = true) ||
                it.route.contains(commandQuery, ignoreCase = true)
        }
        Dialog(onDismissRequest = { showPalette = false; commandQuery = "" }) {
            Surface(shape = RoundedCornerShape(10.dp), color = SurfaceElevated) {
                Column(modifier = Modifier.fillMaxWidth().padding(18.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Text("COMMAND PALETTE", color = TextSecondary, fontSize = 10.sp,
                        fontFamily = FontFamily.Monospace, letterSpacing = 1.2.sp)
                    OutlinedTextField(
                        value = commandQuery,
                        onValueChange = { commandQuery = it },
                        modifier = Modifier.fillMaxWidth(),
                        singleLine = true,
                        placeholder = { Text("Search destinations…") }
                    )
                    LazyColumn(modifier = Modifier.heightIn(max = 340.dp)) {
                        items(filtered) { destination ->
                            Row(
                                modifier = Modifier.fillMaxWidth()
                                    .clickable(role = Role.Button) { navigateTo(destination.route) }
                                    .padding(vertical = 14.dp, horizontal = 8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.SpaceBetween
                            ) {
                                Text(destination.label, color = TextPrimary, fontSize = 13.sp,
                                    fontFamily = FontFamily.Monospace)
                                Text("OPEN  →", color = TextMuted, fontSize = 10.sp,
                                    fontFamily = FontFamily.Monospace)
                            }
                            HorizontalDivider(color = BorderSubtle, thickness = 1.dp)
                        }
                    }
                    if (filtered.isEmpty()) {
                        Text("No matching command", color = TextMuted, fontSize = 12.sp)
                    }
                }
            }
        }
    }
}
