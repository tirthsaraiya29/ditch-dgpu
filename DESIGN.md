# Ditch dGPU Design System

Direction derived from the monochrome charcoal palette shared across `apps/ditch-desktop/ui/src/tokens.css`, `app/src/main/java/com/ditchdgpu/mobile/ui/theme/Color.kt`, and `index.html`.

## Dials

- **ENERGY 1 (Calm):** developer utility focused on reading code, diffs, and tool output.
- **RHYTHM 2 (Balanced):** dense workspace with clear structural pane dividers and a quiet top bar.
- **MOTION 1 (Minimal):** short opacity/color transitions on hover, focus, and panel open; zero endless loops; respects `prefers-reduced-motion: reduce`.

## Palette (WCAG AA Verified)

### Dark Theme (default)

Dark default is intentional: terminal and code-review workspaces are long-session developer tools matching the existing repository palette.

The table below lists the desktop web UI tokens (`apps/ditch-desktop/ui/src/tokens.css`) alongside the Android OLED-charcoal counterparts (`Color.kt`).

| Token | Desktop (`tokens.css`) | Android (`Color.kt`) | Contrast check (desktop) |
|---|---|---|---|
| `--bg-canvas` | `#090909` | `#121212` | base |
| `--bg-surface` | `#101010` | `#1E1E1E` | surface 1 |
| `--bg-panel` | `#151515` | `#222222` | surface 2 |
| `--bg-elevated` | `#1B1B1B` | `#282828` | menus, dialogs |
| `--border` | `#2E2E2E` | `#2E2E2E` | subtle structural divider |
| `--border-strong` | `#5A5A5A` | — | focus ring / active boundary |
| `--text-primary` | `#F1F1F1` | `#FFFFFF` | 17.63:1 on `#090909` (PASS) |
| `--text-secondary` | `#B0B0B0` | `#B3B3B3` | 8.77:1 on `#101010` (PASS) |
| `--text-muted` | `#888888` | `#9A9A9A` | 5.37:1 on `#101010` (PASS) |
| `--accent` | `#E6E6E6` | `#E5E5E5` | primary interactive marker |
| `--accent-ink` | `#090909` | `#121212` | text on accent fill |
| `--warning` | `#D6A45B` | `#D6A45B` | 8.45:1 on `#101010` (PASS) |
| `--error` | `#D66B6B` | `#EF4444` | 5.59:1 on `#101010` (PASS) |
| `--success` | `#82A98A` | `#22C55E` | 7.24:1 on `#101010` (PASS) |

### Light Theme

Working light theme shipped across TUI, Desktop, and Android (toggle in Settings / `/theme`).

| Token | Hex | Contrast check |
|---|---|---|
| `--bg-canvas` | `#F7F7F5` | base |
| `--bg-surface` | `#FFFFFF` | surface 1 |
| `--bg-panel` | `#F0F0EC` | surface 2 |
| `--bg-elevated` | `#E8E8E3` | menus, dialogs |
| `--border` | `#C7C7C0` | subtle structural divider |
| `--border-strong` | `#5A5A54` | focus ring / active boundary |
| `--text-primary` | `#121212` | 17.46:1 on `#F7F7F5` (PASS) |
| `--text-secondary` | `#4A4A46` | 8.90:1 on `#FFFFFF` (PASS) |
| `--text-muted` | `#62625C` | 6.14:1 on `#FFFFFF` (PASS) |
| `--accent` | `#1A1A1A` | primary interactive marker |
| `--accent-ink` | `#F7F7F5` | text on accent fill |
| `--warning` | `#8C5E14` | paired with label |
| `--error` | `#A13030` | paired with label |
| `--success` | `#2E6A42` | paired with label |

## Typography, Radii, and Spacing

- **Sans:** system UI stack (`system-ui, -apple-system, sans-serif`) for navigation, labels, and prose. Chosen for zero download cost and thin-laptop responsiveness.
- **Mono:** `ui-monospace, SFMono-Regular, Menlo, monospace` strictly for code, diffs, file paths, tool commands, and terminal cells.
- **Radii:** `4px` controls, `6px` panels, `8px` dialogs. No all-pill layout.
- **Spacing scale:** `4px`, `8px`, `12px`, `16px`, `24px`.
- **Touch targets:** minimum `44px` / `48dp` on Android and narrow viewports.

## Interaction & Content Rules

- Every data view implements Empty (why + next action), Loading (what is loading), and Error (what failed + recovery action).
- Semantic status colors are always paired with text or an icon label.
- No decorative emoji, no em dashes in UI copy, no unverified metrics, no dead controls.
- Every enabled control is keyboard-operable with a visible focus ring and `cursor: pointer`.
