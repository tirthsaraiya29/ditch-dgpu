package com.ditchdgpu.mobile.ui

import androidx.activity.compose.BackHandler
import android.view.Choreographer
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.tween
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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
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
        var fps by remember { mutableIntStateOf(0) }
        DisposableEffect(state.performanceHud) {
            if (!state.performanceHud) {
                fps = 0
                return@DisposableEffect onDispose { }
            }
            var frames = 0
            var lastNs = System.nanoTime()
            val cb = object : Choreographer.FrameCallback {
                override fun doFrame(frameTimeNanos: Long) {
                    frames++
                    val elapsed = frameTimeNanos - lastNs
                    if (elapsed >= 1_000_000_000L) {
                        fps = ((frames * 1_000_000_000L) / elapsed).toInt()
                        frames = 0
                        lastNs = frameTimeNanos
                    }
                    Choreographer.getInstance().postFrameCallback(this)
                }
            }
            Choreographer.getInstance().postFrameCallback(cb)
            onDispose { Choreographer.getInstance().removeFrameCallback(cb) }
        }

        Box(
            modifier = Modifier
                .fillMaxSize()
                .then(if (state.layoutBounds) Modifier.border(2.dp, Color(0xFFEF4444)) else Modifier),
        ) {
        ModalNavigationDrawer(
            drawerState = drawerState,
            gesturesEnabled = currentScreen == AppScreen.Home,
            drawerContent = {
                SessionDrawerContent(
                    serverId = state.serverId,
                    sessions = state.sessions,
                    activeSessionId = state.activeSession?.id,
                    openSessionIds = state.openSessionIds,
                    groupBy = state.groupBy,
                    openSessionsPinned = state.openSessionsPinned,
                    showListOptions = state.sessionListOptions,
                    inboxSidebar = state.inboxSidebar,
                    onSelectSession = { session ->
                        vm.selectSession(session)
                        backStack.clear()
                        backStack.add(AppScreen.Home)
                        scope.launch { drawerState.close() }
                    },
                    onDeleteSession = { session ->
                        vm.deleteSession(session)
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
                    val durationMs = if (!state.motionMaster) 0 else (250f / state.slowMotion.factor).toInt().coerceIn(50, 2500)
                    if (!state.motionMaster) {
                        fadeIn(tween(0)) togetherWith fadeOut(tween(0))
                    } else if (targetState is AppScreen.Home) {
                        (slideInHorizontally(tween(durationMs)) { -it / 4 } + fadeIn(tween(durationMs))) togetherWith
                            (slideOutHorizontally(tween(durationMs)) { it / 4 } + fadeOut(tween(durationMs)))
                    } else {
                        (slideInHorizontally(tween(durationMs)) { it / 4 } + fadeIn(tween(durationMs))) togetherWith
                            (slideOutHorizontally(tween(durationMs)) { -it / 4 } + fadeOut(tween(durationMs)))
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
                        onOpenFilesPicker = { vm.loadFiles() },
                        onAddAttachment = vm::addAttachment,
                        onRemoveAttachment = vm::removeAttachment,
                        onRecordCallEvent = vm::recordCallEvent,
                        onSend = vm::sendMessage,
                        onStop = vm::stopGeneration,
                        onDeleteSession = vm::deleteSession,
                        onOpenConnections = { navigateTo(AppScreen.Settings(SettingsRoute.Connections)) },
                        onClearError = vm::clearError,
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
                            onSelectDefaultProject = vm::selectProject,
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
                onDismissRequest = {},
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
        if (state.performanceHud) {
            val usedMb = (Runtime.getRuntime().totalMemory() - Runtime.getRuntime().freeMemory()) / (1024 * 1024)
            Text(
                text = "FPS $fps · ${usedMb}MB · ${state.slowMotion.label}",
                color = c.textPrimary,
                fontSize = 11.sp,
                fontFamily = FontFamily.Monospace,
                modifier = Modifier
                    .align(Alignment.TopEnd)
                    .statusBarsPadding()
                    .padding(8.dp)
                    .background(c.elevated.copy(alpha = 0.9f), RoundedCornerShape(6.dp))
                    .padding(horizontal = 8.dp, vertical = 4.dp),
            )
        }
        }
    }
}
