# OpenCode interaction research

Research snapshot: 25 December 2026. OpenCode is used as an interaction reference, not as a backend dependency or source of copied assets.

## Observed interaction patterns

- **Session-first navigation:** OpenCode exposes session listing, creation, switching, tabs and quick-switch commands as first-class operations. Its configuration includes session grouping, scroll behavior, rendered Markdown, token-speed display and permission prompting. See the [official CLI settings documentation](https://opencode.ai/de/docs/cli/config) and [TUI application source](https://github.com/anomalyco/opencode/blob/dev/packages/tui/src/app.tsx).
- **Command discovery:** the TUI registers commands such as new session, switch session, model list, settings and command-palette display. The mobile client should expose only actions it actually implements; it must not list backend operations that are unavailable. See the [TUI application source](https://github.com/anomalyco/opencode/blob/dev/packages/tui/src/app.tsx).
- **Permission visibility:** the documented session permission mode defaults to prompting rather than silently accepting requests. Ditch dGPU must preserve explicit, scoped approval and host-side enforcement; mobile approval is not a substitute for server policy. See [OpenCode CLI settings](https://opencode.ai/de/docs/cli/config).
- **Mobile session library:** the OpenCode mobile guide describes a session library grouped by server and project, with running/recent sessions prioritized and session data remaining server-side. This is a useful mobile translation: show host/project identity in each row and treat the host as source of truth, rather than creating divergent local conversation copies. See [Manage OpenCode Sessions from Mobile](https://www.getopencode.app/docs/guides/sessions/).
- **Technical transcript:** the OpenCode configuration exposes rendered Markdown, grouping, image previews and tokens-per-second presentation as deliberate session-level choices. Ditch dGPU should render structured message/tool events and show performance metadata only when the host emits it.

## Android adaptation

| OpenCode principle | Android adaptation |
|---|---|
| Session list and quick switching | Dedicated Sessions destination; later add session-title switcher and host/project grouping |
| Model picker | Models destination and contextual bottom sheet after host model API exists |
| Command palette | Searchable mobile dialog plus Ctrl+K on external keyboards; current commands are only the five implemented destinations |
| Permission prompts | Explicit request detail and approve/deny controls only after host policy API exists |
| Session tabs | Preserve each bottom-navigation destination state; do not force desktop tabs onto a phone |
| Token speed and context metadata | Compact technical metadata only when supplied by a real host event |
| Server-side sessions | Host is authoritative; local persistence stores client preferences and carefully scoped cache only |

## Scope guard

The command palette in the current Android foundation navigates between implemented destinations only. It does not claim to create sessions, switch models, reconnect hosts, stop generation or execute tools. Those commands are added only alongside real underlying operations.
