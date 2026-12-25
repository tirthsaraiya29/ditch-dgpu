package com.ditchdgpu.mobile.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.ditchdgpu.mobile.ui.components.SessionDrawerContent
import com.ditchdgpu.mobile.ui.screens.*
import com.ditchdgpu.mobile.ui.theme.DitchTheme
import com.ditchdgpu.mobile.ui.theme.LocalDitchColors
import kotlinx.coroutines.launch

private sealed interface AppScreen {
    data object Home : AppScreen
    data class Settings(val route: SettingsRoute) : AppScreen
}

@Composable
fun DitchApp(
    pairUri: android.net.Uri? = null,
    onPairUriConsumed: () -> Unit = {},
    vm: AppViewModel = viewModel(),
) {
    val state by vm.state.collectAsStateWithLifecycle()
    val drawerState = rememberDrawerState(DrawerValue.Closed)
    val scope = rememberCoroutineScope()
    val backStack = remember { mutableStateListOf<AppScreen>(AppScreen.Home) }
    val currentScreen = backStack.lastOrNull() ?: AppScreen.Home

    fun navigateTo(screen: AppScreen) {
        if (backStack.lastOrNull() != screen) {
            backStack.add(screen)
        }
    }

    fun goBack() {
        if (backStack.size > 1) {
            backStack.removeAt(backStack.lastIndex)
        }
    }

    BackHandler(enabled = drawerState.isOpen || backStack.size > 1) {
        if (drawerState.isOpen) {
            scope.launch { drawerState.close() }
        } else {
            goBack()
        }
    }

    LaunchedEffect(pairUri) {
        if (pairUri != null) {
            val url = pairUri.getQueryParameter("url").orEmpty()
            val code = pairUri.getQueryParameter("code").orEmpty()
            val host = pairUri.getQueryParameter("host").orEmpty()
            if (url.isNotBlank() && code.length >= 6) {
                vm.pair(url, code, if (host.isNotBlank()) "Android (${android.os.Build.MODEL})" else "Android companion")
                navigateTo(AppScreen.Settings(SettingsRoute.Connections))
            }
            onPairUriConsumed()
        }
    }

    DitchTheme(themeMode = state.themeMode) {
        val c = LocalDitchColors.current

        ModalNavigationDrawer(
            drawerState = drawerState,
            gesturesEnabled = currentScreen == AppScreen.Home,
            drawerContent = {
                SessionDrawerContent(
                    serverId = state.serverId,
                    sessions = state.sessions,
                    activeSessionId = state.activeSession?.id,
                    onSelectSession = { session ->
                        vm.selectSession(session)
                        backStack.clear()
                        backStack.add(AppScreen.Home)
                        scope.launch { drawerState.close() }
                    },
                    onNewSession = {
                        vm.newSession()
                        backStack.clear()
                        backStack.add(AppScreen.Home)
                        scope.launch { drawerState.close() }
                    },
                    onOpenSettings = {
                        navigateTo(AppScreen.Settings(SettingsRoute.Hub))
                        scope.launch { drawerState.close() }
                    },
                )
            },
        ) {
            AnimatedContent(
                targetState = currentScreen,
                transitionSpec = {
                    if (targetState is AppScreen.Home) {
                        (slideInHorizontally { -it / 4 } + fadeIn()) togetherWith (slideOutHorizontally { it / 4 } + fadeOut())
                    } else {
                        (slideInHorizontally { it / 4 } + fadeIn()) togetherWith (slideOutHorizontally { -it / 4 } + fadeOut())
                    }
                },
                label = "appScreen",
            ) { screen ->
                when (screen) {
                    AppScreen.Home -> HomeScreen(
                        state = state,
                        onOpenDrawer = { scope.launch { drawerState.open() } },
                        onSelectProject = vm::selectProject,
                        onSelectAgent = vm::selectAgent,
                        onSelectModel = vm::selectModel,
                        onOpenModelPicker = vm::triggerModelPickerLoad,
                        onSend = vm::sendMessage,
                        onStop = vm::stopGeneration,
                        onOpenConnections = { navigateTo(AppScreen.Settings(SettingsRoute.Connections)) },
                    )
                    is AppScreen.Settings -> when (screen.route) {
                        SettingsRoute.Hub -> SettingsScreen(
                            state = state,
                            onBack = ::goBack,
                            onNavigate = { navigateTo(AppScreen.Settings(it)) },
                        )
                        SettingsRoute.Appearance -> AppearanceScreen(
                            state = state,
                            onBack = ::goBack,
                            onSelectMode = vm::setThemeMode,
                            onOpenThemes = { navigateTo(AppScreen.Settings(SettingsRoute.Themes)) },
                        )
                        SettingsRoute.Themes -> ThemesPickerScreen(
                            state = state,
                            onBack = ::goBack,
                            onSelectTheme = vm::setSyntaxTheme,
                        )
                        SettingsRoute.Language -> LanguageScreen(
                            state = state,
                            onBack = ::goBack,
                            onSelectLanguage = vm::setLanguage,
                        )
                        SettingsRoute.Sessions -> SessionsSettingsScreen(
                            state = state,
                            onBack = ::goBack,
                            onToggle = vm::updateToggle,
                            onSelectVerbosity = vm::setVerbosity,
                            onSelectGroupBy = vm::setGroupBy,
                        )
                        SettingsRoute.Connections -> ConnectionsScreen(
                            state = state,
                            onBack = ::goBack,
                            onLoad = vm::loadConnections,
                            onPair = vm::pair,
                            onDisconnect = vm::disconnect,
                        )
                        SettingsRoute.Models -> ModelsSettingsScreen(
                            state = state,
                            onBack = ::goBack,
                            onSelectFilterMode = vm::setModelFilterMode,
                            onToggleModel = vm::toggleModelVisibility,
                            onShowEveryModel = vm::showEveryModel,
                            onLoadModels = vm::triggerModelPickerLoad,
                        )
                        SettingsRoute.Voice -> VoiceScreen(
                            state = state,
                            onBack = ::goBack,
                            onToggleVoice = { vm.updateToggle("enableVoice", it) },
                        )
                        SettingsRoute.Notifications -> NotificationsScreen(
                            state = state,
                            onBack = ::goBack,
                            onToggleNotifications = { vm.updateToggle("notificationsEnabled", it) },
                            onSelectNotifyAbout = vm::setNotifyAbout,
                        )
                        SettingsRoute.WhatsNew -> WhatsNewScreen(
                            onBack = ::goBack,
                        )
                        SettingsRoute.Experimental -> ExperimentalScreen(
                            state = state,
                            onBack = ::goBack,
                            onToggle = vm::updateToggle,
                            onVolumeChange = vm::setSoundVolume,
                        )
                        SettingsRoute.Developer -> DeveloperScreen(
                            state = state,
                            onBack = ::goBack,
                            onToggle = vm::updateToggle,
                            onSelectSlowMotion = vm::setSlowMotion,
                        )
                    }
                }
            }
        }

        val approval = state.pendingApprovals.firstOrNull()
        if (approval != null) {
            AlertDialog(
                onDismissRequest = { vm.decideApproval(approval, false) },
                containerColor = c.elevated,
                title = { Text("Approval required", color = c.textPrimary) },
                text = {
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(approval.summary, color = c.textPrimary, fontSize = 14.sp, fontWeight = FontWeight.Medium)
                        Text(
                            "Tool: ${approval.toolName} · SHA-256: ${approval.argsSha256.take(16)}",
                            color = c.textMuted,
                            fontSize = 11.sp,
                            fontFamily = FontFamily.Monospace,
                        )
                        val preview = approval.diffPreview ?: approval.argsJson
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .heightIn(max = 200.dp)
                                .border(1.dp, c.border, RoundedCornerShape(8.dp))
                                .background(c.canvas, RoundedCornerShape(8.dp))
                                .horizontalScroll(rememberScrollState())
                                .padding(8.dp),
                        ) {
                            Text(preview, color = c.textSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
                        }
                    }
                },
                dismissButton = {
                    OutlinedButton(onClick = { vm.decideApproval(approval, false) }, modifier = Modifier.heightIn(min = 48.dp)) {
                        Text("Deny", color = c.error)
                    }
                },
                confirmButton = {
                    Button(onClick = { vm.decideApproval(approval, true) }, modifier = Modifier.heightIn(min = 48.dp)) {
                        Text("Approve once")
                    }
                },
            )
        }
    }
}
