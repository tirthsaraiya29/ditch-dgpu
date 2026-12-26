package com.ditchdgpu.mobile.ui.theme

import androidx.compose.ui.graphics.Color

// OLED-friendly Dark Default (monochrome charcoal palette per DESIGN.md)
internal val DarkCanvas = Color(0xFF121212)
internal val DarkCanvasAlt = Color(0xFF141414)
internal val DarkSurfacePrimary = Color(0xFF1E1E1E)
internal val DarkSurfaceSecondary = Color(0xFF222222)
internal val DarkSurfaceElevated = Color(0xFF282828)
internal val DarkTextPrimary = Color(0xFFFFFFFF)
internal val DarkTextSecondary = Color(0xFFB3B3B3)
internal val DarkTextMuted = Color(0xFF9A9A9A)
internal val DarkBorderSubtle = Color(0xFF2E2E2E)
internal val DarkAccent = Color(0xFFE5E5E5)
internal val DarkAccentInk = Color(0xFF121212)
internal val DarkOnline = Color(0xFF22C55E)
internal val DarkWarning = Color(0xFFD6A45B)
internal val DarkOffline = Color(0xFFEF4444)

// Light Mode
internal val LightCanvas = Color(0xFFF5F5F7)
internal val LightSurfacePrimary = Color(0xFFFFFFFF)
internal val LightSurfaceSecondary = Color(0xFFECECF0)
internal val LightSurfaceElevated = Color(0xFFE3E3E8)
internal val LightTextPrimary = Color(0xFF111111)
internal val LightTextSecondary = Color(0xFF4B5563)
internal val LightTextMuted = Color(0xFF5F6368)
internal val LightBorderSubtle = Color(0xFFDCDCE2)
internal val LightAccent = Color(0xFF1A1A1A)
internal val LightAccentInk = Color(0xFFFFFFFF)
internal val LightOnline = Color(0xFF16A34A)
internal val LightWarning = Color(0xFFB45309)
internal val LightOffline = Color(0xFFDC2626)

data class SyntaxThemePalette(
    val id: String,
    val name: String,
    val swatches: List<Color>,
    val previewBg: Color,
    val previewCard: Color,
    val previewBubble: Color,
    val previewText: Color,
    val previewMuted: Color,
    val keyword: Color,
    val type: Color,
    val property: Color,
    val string: Color,
    val number: Color,
    val comment: Color,
    val inlineCodeBg: Color,
    val inlineCodeText: Color,
)

val AvailableSyntaxThemes: List<SyntaxThemePalette> = listOf(
    SyntaxThemePalette(
        id = "ditch",
        name = "Ditch dGPU",
        swatches = listOf(Color(0xFF6366F1), Color(0xFF22C55E), Color(0xFFE5C07B)),
        previewBg = Color(0xFF141416),
        previewCard = Color(0xFF1C1C20),
        previewBubble = Color(0xFF2B2D36),
        previewText = Color(0xFFF3F4F6),
        previewMuted = Color(0xFF9CA3AF),
        keyword = Color(0xFFC084FC),
        type = Color(0xFF60A5FA),
        property = Color(0xFFF9A8D4),
        string = Color(0xFF86EFAC),
        number = Color(0xFFFCD34D),
        comment = Color(0xFF6B7280),
        inlineCodeBg = Color(0xFF27272E),
        inlineCodeText = Color(0xFF93C5FD),
    ),
    SyntaxThemePalette(
        id = "everforest",
        name = "Everforest",
        swatches = listOf(Color(0xFFA7C080), Color(0xFFDBBC7F), Color(0xFFE67E80)),
        previewBg = Color(0xFF232A2E),
        previewCard = Color(0xFF2D353B),
        previewBubble = Color(0xFF343F44),
        previewText = Color(0xFFD3C6AA),
        previewMuted = Color(0xFF859289),
        keyword = Color(0xFFE67E80),
        type = Color(0xFFDBBC7F),
        property = Color(0xFF7FBBB3),
        string = Color(0xFFA7C080),
        number = Color(0xFFD699B6),
        comment = Color(0xFF7A8478),
        inlineCodeBg = Color(0xFF374247),
        inlineCodeText = Color(0xFFA7C080),
    ),
    SyntaxThemePalette(
        id = "flexoki",
        name = "Flexoki",
        swatches = listOf(Color(0xFFDA702C), Color(0xFF3AA99F), Color(0xFF8B7EC8)),
        previewBg = Color(0xFF100F0F),
        previewCard = Color(0xFF1C1B1A),
        previewBubble = Color(0xFF282726),
        previewText = Color(0xFFCECDC3),
        previewMuted = Color(0xFF878580),
        keyword = Color(0xFFDA702C),
        type = Color(0xFFD0A215),
        property = Color(0xFF3AA99F),
        string = Color(0xFF879A39),
        number = Color(0xFF8B7EC8),
        comment = Color(0xFF575653),
        inlineCodeBg = Color(0xFF282726),
        inlineCodeText = Color(0xFF4385BE),
    ),
    SyntaxThemePalette(
        id = "github",
        name = "GitHub",
        swatches = listOf(Color(0xFFFF7B72), Color(0xFF79C0FF), Color(0xFFD2A8FF)),
        previewBg = Color(0xFF0D1117),
        previewCard = Color(0xFF161B22),
        previewBubble = Color(0xFF1F2937),
        previewText = Color(0xFFC9D1D9),
        previewMuted = Color(0xFF8B949E),
        keyword = Color(0xFFFF7B72),
        type = Color(0xFF79C0FF),
        property = Color(0xFFD2A8FF),
        string = Color(0xFFA5D6FF),
        number = Color(0xFF79C0FF),
        comment = Color(0xFF8B949E),
        inlineCodeBg = Color(0xFF21262D),
        inlineCodeText = Color(0xFF79C0FF),
    ),
    SyntaxThemePalette(
        id = "vscode",
        name = "VS Code",
        swatches = listOf(Color(0xFF569CD6), Color(0xFF4EC9B0), Color(0xFFCE9178)),
        previewBg = Color(0xFF1E1E1E),
        previewCard = Color(0xFF252526),
        previewBubble = Color(0xFF2D2D30),
        previewText = Color(0xFFD4D4D4),
        previewMuted = Color(0xFF808080),
        keyword = Color(0xFF569CD6),
        type = Color(0xFF4EC9B0),
        property = Color(0xFF9CDCFE),
        string = Color(0xFFCE9178),
        number = Color(0xFFB5CEA8),
        comment = Color(0xFF6A9955),
        inlineCodeBg = Color(0xFF333337),
        inlineCodeText = Color(0xFF9CDCFE),
    ),
    SyntaxThemePalette(
        id = "witch-hazel",
        name = "Witch Hazel",
        swatches = listOf(Color(0xFFC5A3FF), Color(0xFFFFB8D1), Color(0xFF80FFEA)),
        previewBg = Color(0xFF282634),
        previewCard = Color(0xFF333042),
        previewBubble = Color(0xFF433E56),
        previewText = Color(0xFFF8F8F2),
        previewMuted = Color(0xFFA8A0C0),
        keyword = Color(0xFFFFB8D1),
        type = Color(0xFFC5A3FF),
        property = Color(0xFF80FFEA),
        string = Color(0xFFFFF3A8),
        number = Color(0xFFC5A3FF),
        comment = Color(0xFF847CA0),
        inlineCodeBg = Color(0xFF433E56),
        inlineCodeText = Color(0xFF80FFEA),
    ),
    SyntaxThemePalette(
        id = "zenburn",
        name = "Zenburn",
        swatches = listOf(Color(0xFFF0DFAF), Color(0xFFCC9393), Color(0xFF7F9F7F)),
        previewBg = Color(0xFF2B2B2B),
        previewCard = Color(0xFF383838),
        previewBubble = Color(0xFF444444),
        previewText = Color(0xFFDCDCCC),
        previewMuted = Color(0xFF9F9F9F),
        keyword = Color(0xFFF0DFAF),
        type = Color(0xFF8CD0D3),
        property = Color(0xFFDFAFAF),
        string = Color(0xFFCC9393),
        number = Color(0xFF8CD0D3),
        comment = Color(0xFF7F9F7F),
        inlineCodeBg = Color(0xFF4F4F4F),
        inlineCodeText = Color(0xFFF0DFAF),
    ),
)

fun findSyntaxTheme(id: String): SyntaxThemePalette =
    AvailableSyntaxThemes.firstOrNull { it.id == id } ?: AvailableSyntaxThemes.first()
