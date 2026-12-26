# Android design system

## Direction

OpenCode is the primary interaction reference: compact technical hierarchy, session-first navigation, terminal-inspired metadata, restrained surfaces and contextual controls. Its session commands, model picker, command palette, permission prompts and mobile session library informed the interaction mapping documented in [OpenCode interaction research](opencode-reference.md).

The Android app translates these principles into touch-first native navigation rather than copying a desktop terminal layout. The existing website's editorial typography and restrained high-contrast approach are compatible secondary context. The Android app follows the mobile brief's neutral monochrome palette rather than inheriting a bright brand accent.

## Tokens (from `Color.kt`)

| Token | Dark | Light | Usage |
|---|---|---|---|
| Canvas | `#121212` | `#F5F5F7` | Main background |
| Primary surface | `#1E1E1E` | `#FFFFFF` | App chrome |
| Secondary surface | `#222222` | `#ECECF0` | Grouped content |
| Elevated surface | `#282828` | `#E3E3E8` | Menus and overlays |
| Primary text | `#FFFFFF` | `#111111` | Main content |
| Secondary text | `#B3B3B3` | `#4B5563` | Supporting content |
| Muted text | `#9A9A9A` | `#5F6368` | Metadata |
| Border | `#2E2E2E` | `#DCDCE2` | Dividers |
| Accent | `#E5E5E5` | `#1A1A1A` | Selected/primary affordances |
| Warning | `#D6A45B` | `#B45309` | Pending/unavailable caution |
| Error | `#EF4444` | `#DC2626` | Actual failures |
| Success | `#22C55E` | `#16A34A` | Verified success only |

Theme mode supports **Dark** (default), **Light**, and **System** (`Theme.kt`).

## Typography

- Sans-serif for headings and readable content.
- Monospaced labels for protocol state, host metadata, model identifiers and metrics.
- Uppercase technical labels are used selectively.
- Avoid all-monospace body copy and excessive letter spacing.

## Layout and interaction

- Drawer-based navigation (`DitchApp.kt`) with session grouping (`None`/`Project`/`Date`), pinned sessions, and settings/diagnostics views.
- Flat surfaces and fine separators instead of large rounded cards.
- Host status reflects live `ditchd` connection state (`DitchApiClient.kt`) and shows disconnected until paired.
- Use sheets for contextual selection and Android insets with lifecycle-aware state collection.
- Primary controls must have meaningful semantics and behavior.

## Component inventory

The app implements app chrome, drawer navigation, session lists, message/parts rendering, model picker/filters, hardware telemetry views, settings sections, and diagnostics viewers (`App Log`, `Network`, `Session Lab`, `Server Details`). Remaining components should only be listed as complete once verified on-device.
