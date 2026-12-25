# Android design system

## Direction

OpenCode is the primary interaction reference: compact technical hierarchy, session-first navigation, terminal-inspired metadata, restrained surfaces and contextual controls. Its session commands, model picker, command palette, permission prompts and mobile session library informed the interaction mapping documented in [OpenCode interaction research](opencode-reference.md).

The Android app translates these principles into touch-first native navigation rather than copying a desktop terminal layout. The existing website's editorial typography and restrained high-contrast approach are compatible secondary context. The Android app follows the mobile brief's neutral monochrome palette rather than inheriting a bright brand accent.

## Tokens

| Token | Value | Usage |
|---|---|---|
| Canvas | `#090909` | Main background |
| Primary surface | `#101010` | App chrome |
| Secondary surface | `#151515` | Grouped content |
| Elevated surface | `#1B1B1B` | Menus and overlays |
| Primary text | `#F1F1F1` | Main content |
| Secondary text | `#A0A0A0` | Supporting content |
| Muted text | `#686868` | Metadata |
| Border | `#292929` | Dividers |
| Accent | `#E6E6E6` | Selected/primary affordances |
| Warning | `#D6A45B` | Pending/unavailable caution |
| Error | `#D66B6B` | Actual failures |
| Success | `#82A98A` | Verified success only |

Dark appearance is fixed. There is no light-mode setting.

## Typography

- Sans-serif for headings and readable content.
- Monospaced labels for protocol state, host metadata, model identifiers and metrics.
- Uppercase technical labels are used selectively.
- Avoid all-monospace body copy and excessive letter spacing.

## Layout and interaction

- Five persistent destinations: Chat, Sessions, Models, Hardware, Settings.
- Flat surfaces and fine separators instead of large rounded cards.
- Host status appears as explicitly disconnected until a real authenticated connection is established.
- Host-dependent screens use honest unavailable states; no sample hosts, sessions, models, tool events or telemetry.
- Command palette is searchable, keyboard-accessible with Ctrl+K and currently exposes only destination navigation.
- Use sheets for contextual selection once the corresponding data and actions exist.
- Use Android insets and lifecycle-aware state collection as interactive flows are implemented.
- Primary controls must have meaningful semantics and behavior.

## Component inventory

The foundation implements app chrome, destination navigation, command palette, eyebrow labels, screen titles, host status and unavailable states. The following remain design targets and must not be reported as implemented yet:

- TechnicalLabel
- StatusIndicator
- HostStatusRow with live connection state
- ModelSelector
- SessionListItem
- MessageBlock
- CodeBlock
- TerminalOutput
- ToolExecutionCard
- PermissionRequest
- ContextUsageIndicator
- TokenSpeedIndicator
- HardwareMetric
- ConnectionStatus
- SettingsSection
- InlineError
