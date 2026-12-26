import {
  api,
  type AgentMode,
  type ContextTelemetry,
  type DeviceInfo,
  type DiscoveredModel,
  type GitInfo,
  type KvQuant,
  type PendingApproval,
  type ProjectEntry,
  type ProviderEntry,
  type ResidencyPolicy,
  type RuntimeConfig,
  type Session,
  type TelemetrySnapshot,
  type WorkspaceStatus,
} from "./api";

type ModalKind = "none" | "palette" | "settings" | "files" | "models" | "projects";
type SettingsTab = "general" | "display" | "advanced" | "shortcuts" | "servers" | "providers" | "models";
type InspectorTab = "files" | "context";
type ServerPopTab = "mcp" | "lsp" | "plugins" | "engine";
type EffortLevel = "default" | "low" | "medium" | "high";

interface DesktopPrefs {
  newLayout: boolean;
  language: string;
  autoAccept: boolean;
  terminalShell: string;
  showReasoning: boolean;
  expandShellTools: boolean;
  pinchToZoom: boolean;
  showFileTree: boolean;
  showCommandPalette: boolean;
  showServerStatus: boolean;
  showAgent: boolean;
  theme: "dark" | "light";
}

interface TermEntry {
  cmd: string;
  output: string;
  exitCode: number;
  durationMs: number;
}

interface TermTab {
  id: string;
  title: string;
  entries: TermEntry[];
  input: string;
  busy: boolean;
}

const DEFAULT_PREFS: DesktopPrefs = {
  newLayout: true,
  language: "English",
  autoAccept: false,
  terminalShell: "auto",
  showReasoning: true,
  expandShellTools: false,
  pinchToZoom: true,
  showFileTree: true,
  showCommandPalette: true,
  showServerStatus: true,
  showAgent: true,
  theme: "dark",
};

function loadPrefs(): DesktopPrefs {
  try {
    const raw = localStorage.getItem("ditch-desktop-prefs");
    if (raw) return { ...DEFAULT_PREFS, ...JSON.parse(raw) };
  } catch { /* ignore */ }
  const legacyTheme = localStorage.getItem("ditch-theme");
  return { ...DEFAULT_PREFS, theme: legacyTheme === "light" ? "light" : "dark" };
}

function savePrefs(p: DesktopPrefs) {
  localStorage.setItem("ditch-desktop-prefs", JSON.stringify(p));
  localStorage.setItem("ditch-theme", p.theme);
}

const SLASH_COMMANDS = [
  { cmd: "/compact", desc: "Summarize earlier turns to reduce context usage" },
  { cmd: "/init", desc: "Generate or refresh workspace AGENTS.md rules" },
  { cmd: "/terminal", desc: "Toggle integrated bottom terminal drawer" },
  { cmd: "/model", desc: "Quick-switch active model" },
  { cmd: "/mode", desc: "Toggle between Build and Plan mode" },
  { cmd: "/status", desc: "Show hardware telemetry & server status" },
  { cmd: "/pair", desc: "Open Android companion pairing" },
];

const SHORTCUTS = [
  { label: "Command palette", keys: "Ctrl+K / Cmd+K" },
  { label: "New session tab", keys: "Ctrl+N" },
  { label: "Close active tab", keys: "Ctrl+W" },
  { label: "Switch open tab 1..9", keys: "Ctrl+1..9" },
  { label: "Toggle sidebar", keys: "Ctrl+B / Cmd+B" },
  { label: "Toggle terminal drawer", keys: "Ctrl+`" },
  { label: "Toggle Build / Plan mode", keys: "Tab (empty composer)" },
  { label: "Send message", keys: "Enter" },
  { label: "New line in composer", keys: "Shift+Enter" },
  { label: "Close modal / deny prompt", keys: "Escape" },
];

function loadOpenTabs(): string[] {
  try {
    const raw = localStorage.getItem("ditch-open-tabs");
    return raw ? (JSON.parse(raw) as string[]) : [];
  } catch {
    return [];
  }
}

const state = {
  prefs: loadPrefs(),
  version: "0.1.0",
  projectRoot: "",
  projects: [] as ProjectEntry[],
  git: { is_repo: false, branch: null, changes: [] } as GitInfo,
  workspace: null as WorkspaceStatus | null,
  sessions: [] as Session[],
  openTabIds: loadOpenTabs(),
  activeId: null as string | null, // null = Home / New Session canvas
  active: null as Session | null,
  contextTel: null as ContextTelemetry | null,
  search: "",
  sidebarOpen: window.innerWidth > 960,
  inspectorOpen: false,
  inspectorTab: "files" as InspectorTab,
  fileFilter: "",
  selectedFile: null as string | null,
  selectedFileContent: "",
  selectedFileIsDiff: false,
  showRawMessages: false,
  mode: "build" as AgentMode,
  model: "ditch-local",
  models: [] as { id: string; provider: string; ownedBy?: string }[],
  modelsDir: null as string | null,
  modelsDirInput: "",
  selectedModelPath: null as string | null,
  discoveredModels: [] as DiscoveredModel[],
  modelsDirLoading: false,
  modelsDirError: "",
  focusModelsDirInput: false,
  settingsError: "",
  modelsLoading: false,
  modelsError: "",
  hoveredModel: null as string | null,
  providers: [] as ProviderEntry[],
  effort: "default" as EffortLevel,
  files: [] as string[],
  filesLoading: false,
  filesError: "",
  sessionsLoading: true,
  sessionsError: "",
  workspaceLoading: false,
  workspaceError: "",
  attachments: [] as string[],
  input: "",
  slashIdx: 0,
  mentionIdx: 0,
  mentionDismissed: false,
  streamingText: "",
  streamingReasoning: "",
  liveTools: new Map<string, { id: string; name: string; status: string; output?: string | null; diff?: string | null; duration_ms?: number | null }>(),
  busy: false,
  error: "",
  toast: "",
  telemetry: null as TelemetrySnapshot | null,
  config: null as RuntimeConfig | null,
  devices: [] as DeviceInfo[],
  pairInfo: null as { code: string; suggested_url: string; host_name?: string; qr_payload?: string; qr_svg?: string } | null,
  approvals: [] as PendingApproval[],
  serverPopOpen: false,
  serverPopTab: "mcp" as ServerPopTab,
  modal: "none" as ModalKind,
  settingsTab: "general" as SettingsTab,
  modalQuery: "",
  terminalOpen: false,
  termTabs: [{ id: "t1", title: "Terminal 1", entries: [], input: "", busy: false }] as TermTab[],
  activeTermId: "t1",
  newProjectPath: "",
  zoom: 1,
};

const app = document.getElementById("app")!;

const esc = (s: string) =>
  s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

const MARK_SVG = `<svg class="mark-svg brand-mark" viewBox="0 0 64 64" aria-hidden="true" focusable="false"><g fill="currentColor"><circle cx="12" cy="12" r="3.1"/><circle cx="22" cy="12" r="3.1"/><circle cx="32" cy="12" r="3.1"/><circle cx="42" cy="12" r="3.1"/><circle cx="12" cy="22" r="3.1"/><circle cx="42" cy="22" r="3.1"/><circle cx="12" cy="32" r="3.1"/><circle cx="42" cy="32" r="3.1"/><circle cx="12" cy="42" r="3.1"/><circle cx="42" cy="42" r="3.1"/><circle cx="12" cy="52" r="3.1"/><circle cx="22" cy="52" r="3.1"/><circle cx="32" cy="52" r="3.1"/><circle cx="42" cy="52" r="3.1"/></g><circle cx="52" cy="12" r="3.1" fill="#d83a32"/></svg>`;
const FOLDER_SVG = `<svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true" focusable="false"><path d="M1.5 3.5h4.2l1.3 1.5h7.5v7.5h-13z"/></svg>`;
const BRANCH_SVG = `<svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true" focusable="false"><circle cx="4" cy="3.5" r="1.5"/><circle cx="4" cy="12.5" r="1.5"/><circle cx="12" cy="5.5" r="1.5"/><path d="M4 5v6M12 7c0 2.5-3 3-8 4"/></svg>`;

function persistTabs() {
  localStorage.setItem("ditch-open-tabs", JSON.stringify(state.openTabIds));
}

function showToast(msg: string) {
  state.toast = msg;
  render();
  window.setTimeout(() => {
    if (state.toast === msg) {
      state.toast = "";
      render();
    }
  }, 3200);
}

function fmtTime(ms?: number): string {
  if (!ms) return "--";
  try {
    return new Date(ms).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  } catch {
    return "--";
  }
}

function fmtNum(n: number): string {
  return n.toLocaleString();
}

function fmtBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const gib = bytes / (1024 * 1024 * 1024);
  if (gib >= 1) return `${gib.toFixed(gib >= 10 ? 1 : 2)} GB`;
  const mib = bytes / (1024 * 1024);
  if (mib >= 1) return `${mib.toFixed(mib >= 100 ? 0 : 1)} MB`;
  return `${Math.round(bytes / 1024)} KB`;
}

function fmtNs(ns: number): string {
  if (!Number.isFinite(ns) || ns <= 0) return "0 us";
  if (ns >= 1_000_000) return `${(ns / 1_000_000).toFixed(1)} ms`;
  return `${Math.round(ns / 1_000)} us`;
}

function residencyLabel(policy: ResidencyPolicy): string {
  if (policy === "full_ram") return "Full RAM";
  if (policy === "hybrid_kv_budget") return "KV Budget";
  return "SSD Stream";
}

function residencyClass(policy: ResidencyPolicy): string {
  return policy === "full_ram" ? "ok" : "warn";
}

function approxTokens(text: string): number {
  return text.length ? Math.ceil(text.length / 4) : 0;
}

function selectedDiscoveredModel(): DiscoveredModel | null {
  if (!state.selectedModelPath) return null;
  return state.discoveredModels.find((m) => m.path === state.selectedModelPath) ?? null;
}

function engineStatusLine(): string {
  const eng = state.telemetry?.engine;
  if (!eng) {
    const backend = state.config?.engine_backend ?? "auto";
    const power = state.config?.power_mode ?? "balanced";
    return `${backend} · ${power}`;
  }
  const bits = [
    eng.active_backend || "auto",
    eng.worker_threads ? `${eng.worker_threads}t` : null,
    eng.power_mode || "balanced",
    eng.bottleneck || null,
  ].filter(Boolean);
  return bits.join(" · ");
}

function copyText(btn: HTMLButtonElement, text: string) {
  const markCopied = () => {
    const orig = btn.dataset.origLabel || btn.textContent || "Copy";
    btn.dataset.origLabel = orig;
    btn.textContent = "Copied";
    btn.classList.add("copied");
    window.setTimeout(() => {
      btn.textContent = orig;
      btn.classList.remove("copied");
    }, 1500);
  };
  if (navigator.clipboard?.writeText) {
    navigator.clipboard.writeText(text).then(markCopied).catch(() => showToast("Copy failed"));
  } else {
    showToast("Clipboard unavailable");
  }
}

function projectBaseName(p: string): string {
  const parts = p.replace(/\\/g, "/").split("/").filter(Boolean);
  return parts[parts.length - 1] || p || "Project";
}

function renderDiffWithLines(diff: string): string {
  return diff
    .split("\n")
    .map((line, i) => {
      const cls =
        line.startsWith("+") && !line.startsWith("+++")
          ? "diff-add"
          : line.startsWith("-") && !line.startsWith("---")
          ? "diff-del"
          : line.startsWith("@@")
          ? "diff-hunk"
          : "";
      return `<div class="diff-line ${cls}"><span class="diff-ln">${i + 1}</span><span>${esc(line)}</span></div>`;
    })
    .join("");
}

function renderCodeWithLines(content: string): string {
  return content
    .split("\n")
    .slice(0, 600)
    .map((line, i) => `<div class="diff-line"><span class="diff-ln">${i + 1}</span><span>${esc(line)}</span></div>`)
    .join("");
}

function renderMarkdown(text: string): string {
  const parts = text.split(/```/);
  return parts
    .map((chunk, i) => {
      if (i % 2 === 1) {
        const nl = chunk.indexOf("\n");
        const lang = nl >= 0 ? chunk.slice(0, nl).trim() || "code" : "code";
        const code = nl >= 0 ? chunk.slice(nl + 1) : chunk;
        return `<div class="code-block-wrap"><div class="code-block-head"><span>${esc(lang)}</span><button type="button" class="copy-btn" data-copy-code aria-label="Copy ${esc(lang)} code">Copy</button></div><pre><code>${esc(code)}</code></pre></div>`;
      }
      return chunk
        .split(/\n{2,}/)
        .filter((p) => p.trim().length > 0)
        .map((block) => {
          const lines = block.split("\n");
          if (lines.every((l) => /^[-*]\s+/.test(l.trim()))) {
            return `<ul>${lines.map((l) => `<li>${inlineMd(l.trim().slice(2))}</li>`).join("")}</ul>`;
          }
          if (/^###\s+/.test(block)) return `<h3>${inlineMd(block.slice(4))}</h3>`;
          if (/^##\s+/.test(block)) return `<h2>${inlineMd(block.slice(3))}</h2>`;
          if (/^#\s+/.test(block)) return `<h1>${inlineMd(block.slice(2))}</h1>`;
          return `<p>${inlineMd(block)}</p>`;
        })
        .join("");
    })
    .join("");
}

function inlineMd(s: string): string {
  return esc(s)
    .replace(/`([^`]+)`/g, "<code>$1</code>")
    .replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>");
}

function statusClass(status: string): string {
  if (status === "succeeded") return "status-ok";
  if (status === "denied" || status === "failed") return "status-err";
  return "status-warn";
}

function activeSlashMatches() {
  if (!state.input.startsWith("/") || state.input.includes(" ")) return [];
  const q = state.input.toLowerCase();
  return SLASH_COMMANDS.filter((c) => c.cmd.startsWith(q));
}

function activeMentionQuery(): { start: number; query: string } | null {
  if (state.mentionDismissed) return null;
  const match = /(?:^|\s)@([^\s]*)$/.exec(state.input);
  if (!match) return null;
  const query = match[1] ?? "";
  const start = state.input.length - query.length - 1;
  return { start, query };
}

function activeMentionMatches(): string[] {
  const m = activeMentionQuery();
  if (!m) return [];
  const q = m.query.toLowerCase();
  return state.files.filter((f) => !q || f.toLowerCase().includes(q)).slice(0, 8);
}

function hwGridHtml(): string {
  const tel = state.telemetry;
  const cpuPct = tel?.cpu_usage_percent != null ? Math.min(100, Math.max(0, tel.cpu_usage_percent)) : null;
  const ramPct = tel && tel.memory_total_mib > 0 ? Math.min(100, (tel.memory_used_mib / tel.memory_total_mib) * 100) : null;
  const batPct = tel?.battery_percent != null ? Math.min(100, Math.max(0, tel.battery_percent)) : null;
  const barCls = (pct: number | null, invert = false) => {
    if (pct == null) return "";
    if (invert) return pct <= 15 ? "err" : pct <= 30 ? "warn" : "";
    return pct >= 90 ? "err" : pct >= 75 ? "warn" : "";
  };
  const ramVal = tel ? `${(tel.memory_used_mib / 1024).toFixed(1)}/${(tel.memory_total_mib / 1024).toFixed(0)}G` : "--";
  return `
    <div class="hw-bar-row">
      <span class="lbl">CPU</span>
      <span class="hw-track" aria-hidden="true"><span class="hw-fill ${barCls(cpuPct)}" style="width:${cpuPct != null ? cpuPct.toFixed(0) : 0}%;"></span></span>
      <span class="val">${cpuPct != null ? `${cpuPct.toFixed(0)}%` : "--"}</span>
    </div>
    <div class="hw-bar-row">
      <span class="lbl">RAM</span>
      <span class="hw-track" aria-hidden="true"><span class="hw-fill ${barCls(ramPct)}" style="width:${ramPct != null ? ramPct.toFixed(0) : 0}%;"></span></span>
      <span class="val">${ramVal}</span>
    </div>
    <div class="hw-bar-row">
      <span class="lbl">BAT</span>
      <span class="hw-track" aria-hidden="true"><span class="hw-fill ${barCls(batPct, true)}" style="width:${batPct != null ? batPct.toFixed(0) : 0}%;"></span></span>
      <span class="val">${batPct != null ? `${batPct}%${tel?.on_ac_power ? "+" : ""}` : "--"}</span>
    </div>
    <div class="hw-temp-row">
      <span class="lbl">TEMP</span>
      <span class="val">${tel?.max_temp_celsius != null ? `${tel.max_temp_celsius.toFixed(0)}C` : "--"}</span>
    </div>
  `;
}

function liveStreamInnerHtml(): string {
  return `
    <div class="msg-head"><span class="msg-role">Assistant</span><span class="status-warn">streaming...</span></div>
    ${state.streamingReasoning && state.prefs.showReasoning ? `<details class="thinking"><summary>Reasoning</summary><pre class="tool-body">${esc(state.streamingReasoning)}</pre></details>` : ""}
    ${state.streamingText ? `<div class="msg-body">${renderMarkdown(state.streamingText)}</div>` : ""}
    ${Array.from(state.liveTools.values())
      .map(
        (t) => `<details class="tool-card" open>
          <summary><span>${esc(t.name)}</span><span class="${statusClass(t.status)}">${esc(t.status)}</span></summary>
          ${t.diff ? `<div class="tool-body">${renderDiffWithLines(t.diff)}</div>` : t.output ? `<pre class="tool-body">${esc(t.output)}</pre>` : ""}
        </details>`,
      )
      .join("")}
  `;
}

function patchTelemetryDom() {
  const tel = state.telemetry;
  const grid = document.getElementById("hw-grid");
  if (grid) grid.innerHTML = hwGridHtml();
  const engLine = document.getElementById("btn-engine-status");
  if (engLine) engLine.textContent = engineStatusLine();
  const label = document.getElementById("server-status-label");
  if (label) label.textContent = tel?.inference_reachable ? "Online" : "Offline";
  const dot = document.querySelector("#btn-server-status .status-dot");
  if (dot) {
    dot.classList.toggle("online", Boolean(tel?.inference_reachable));
    dot.classList.toggle("warn", !tel?.inference_reachable);
  }
}

function patchLiveStreamDom() {
  const tr = document.getElementById("transcript");
  if (!tr) {
    render();
    return;
  }
  const nearBottom = tr.scrollHeight - tr.scrollTop - tr.clientHeight < 80;
  let el = document.getElementById("live-stream-msg");
  if (!el) {
    const inner = tr.querySelector(".transcript-inner");
    if (!inner) {
      render();
      return;
    }
    el = document.createElement("article");
    el.id = "live-stream-msg";
    el.className = "msg";
    const strip = inner.querySelector(".summary-strip");
    inner.insertBefore(el, strip ?? null);
  }
  el.innerHTML = liveStreamInnerHtml();
  if (nearBottom) tr.scrollTop = tr.scrollHeight;
}

function applyTheme() {
  document.documentElement.setAttribute("data-theme", state.prefs.theme);
  (document.body.style as CSSStyleDeclaration & { zoom?: string }).zoom =
    state.zoom !== 1 ? String(state.zoom) : "";
}

function renderComposerCard(isHome: boolean): string {
  const slash = activeSlashMatches();
  const mentionQ = activeMentionQuery();
  const mentions = slash.length === 0 ? activeMentionMatches() : [];
  const placeholder = "Ask anything, / for commands, @ for context...";
  return `
    <div class="composer-card">
      ${
        slash.length > 0
          ? `<div class="slash-popup" role="listbox" aria-label="Slash commands">
              ${slash
                .map(
                  (c, idx) => `
                  <button type="button" role="option" aria-selected="${idx === state.slashIdx}" class="slash-item ${idx === state.slashIdx ? "selected" : ""}" data-slash="${esc(c.cmd)}">
                    <span class="slash-cmd">${esc(c.cmd)}</span>
                    <span class="slash-desc">${esc(c.desc)}</span>
                  </button>`,
                )
                .join("")}
            </div>`
          : mentionQ
          ? `<div class="slash-popup" role="listbox" aria-label="Mention project files">
              ${
                state.filesLoading
                  ? `<div class="state-msg">Loading workspace files...</div>`
                  : state.filesError
                  ? `<div class="state-msg err">Could not load files: ${esc(state.filesError)}. Check that ditchd is running.</div>`
                  : mentions.length === 0
                  ? `<div class="state-msg">No matching files for "${esc(mentionQ.query)}".</div>`
                  : mentions
                      .map(
                        (f, idx) => `
                        <button type="button" role="option" aria-selected="${idx === state.mentionIdx}" class="slash-item ${idx === state.mentionIdx ? "selected" : ""}" data-mention="${esc(f)}">
                          <span class="slash-cmd">${esc(f)}</span>
                          <span class="slash-desc">attach</span>
                        </button>`,
                      )
                      .join("")
              }
            </div>`
          : ""
      }
      ${
        state.attachments.length > 0
          ? `<div class="composer-attachments">${state.attachments
              .map(
                (f) =>
                  `<span class="chip">${esc(f)} <button type="button" data-rm-file="${esc(f)}" aria-label="Remove ${esc(f)}"><span aria-hidden="true">×</span></button></span>`,
              )
              .join("")}</div>`
          : ""
      }
      <label class="sr-only" for="composer">Message prompt</label>
      <textarea id="composer" class="composer-input" rows="${isHome ? 2 : 1}" placeholder="${placeholder}">${esc(state.input)}</textarea>
      <div class="composer-toolbar">
        <div class="composer-tools-left">
          <button type="button" class="pill-btn" id="btn-attach-file" title="Attach file or context" aria-label="Attach file or context"><span aria-hidden="true">+</span></button>
          ${
            state.prefs.showAgent
              ? `<button type="button" class="pill-btn ${state.mode === "build" ? "accent" : ""}" id="btn-mode-toggle" title="Toggle execution mode (Build / Plan)">
                  ${state.mode === "build" ? "Build" : "Plan"}
                </button>`
              : ""
          }
          <button type="button" class="pill-btn" id="btn-open-models" title="Select model">${esc(state.model)}</button>
          <select id="effort-select" class="pill-select" title="Reasoning effort" aria-label="Reasoning effort">
            ${(["default", "low", "medium", "high"] as EffortLevel[])
              .map((lv) => `<option value="${lv}" ${state.effort === lv ? "selected" : ""}>${lv[0].toUpperCase() + lv.slice(1)}</option>`)
              .join("")}
          </select>
        </div>
        <div class="composer-tools-right">
          <span class="composer-tok-count" id="composer-tok-count" aria-live="off">${state.input.length ? `~${approxTokens(state.input)} tok` : ""}</span>
          ${
            state.busy
              ? `<button type="button" class="send-btn stop" id="btn-stop" title="Stop generation" aria-label="Stop generation"><span aria-hidden="true">■</span></button>`
              : `<button type="button" class="send-btn" id="btn-send" title="Send (Enter)" aria-label="Send message"><span aria-hidden="true">↑</span></button>`
          }
        </div>
      </div>
    </div>
  `;
}

function renderTopBar(): string {
  const tel = state.telemetry;
  const openSessions = state.openTabIds
    .map((id) => state.sessions.find((s) => s.id === id))
    .filter((s): s is Session => Boolean(s));

  return `
    <header class="topbar">
      <div class="topbar-left">
        <button type="button" class="icon-btn" id="btn-toggle-sidebar" title="Toggle sidebar" aria-label="Toggle sidebar" aria-expanded="${state.sidebarOpen}"><span aria-hidden="true">☰</span></button>
        <div class="tab-strip" role="tablist" aria-label="Session tabs">
          ${
            state.prefs.newLayout
              ? openSessions
                  .map(
                    (s) => `
                  <div class="session-tab ${state.activeId === s.id ? "active" : ""}" role="tab" aria-selected="${state.activeId === s.id}">
                    <button type="button" class="tab-title" data-tab-sid="${s.id}">${esc(s.title)}</button>
                    <button type="button" class="tab-close" data-close-tab="${s.id}" aria-label="Close ${esc(s.title)}"><span aria-hidden="true">×</span></button>
                  </div>`,
                  )
                  .join("")
              : ""
          }
          <button type="button" class="icon-btn" id="btn-new-tab" title="New session tab" aria-label="New session tab"><span aria-hidden="true">+</span></button>
        </div>
      </div>
      <div class="topbar-right">
        ${
          state.prefs.showServerStatus
            ? `<button type="button" class="icon-btn ${state.serverPopOpen ? "active" : ""}" id="btn-server-status" title="Server and integration status" aria-label="Server status" aria-expanded="${state.serverPopOpen}">
                <span class="status-dot ${tel?.inference_reachable ? "online" : "warn"}" aria-hidden="true"></span>
                <span id="server-status-label" class="status-label-text">${tel?.inference_reachable ? "Online" : "Offline"}</span>
              </button>`
            : ""
        }
        ${
          state.prefs.showCommandPalette
            ? `<button type="button" class="icon-btn" id="btn-open-palette" title="Command palette (Ctrl+K)" aria-label="Command palette">⌘K</button>`
            : ""
        }
        <button type="button" class="icon-btn ${state.terminalOpen ? "active" : ""}" id="btn-toggle-terminal" title="Toggle terminal drawer (/terminal)" aria-label="Toggle terminal drawer" aria-expanded="${state.terminalOpen}"><span aria-hidden="true">&gt;_</span></button>
        <button type="button" class="icon-btn ${state.inspectorOpen ? "active" : ""}" id="btn-toggle-inspector" title="Toggle Files / Context panel" aria-label="Toggle inspector panel" aria-expanded="${state.inspectorOpen}"><span aria-hidden="true">◫</span></button>
        <button type="button" class="icon-btn" id="btn-open-settings" title="Settings" aria-label="Settings"><span aria-hidden="true">⚙</span></button>
        ${state.serverPopOpen ? renderServerPopover() : ""}
      </div>
    </header>
  `;
}

function renderServerPopover(): string {
  const ws = state.workspace;
  const tel = state.telemetry;
  let body = "";
  if (state.workspaceLoading) {
    body = `<div class="state-msg">Loading workspace status...</div>`;
  } else if (state.workspaceError) {
    body = `<div class="state-msg err">Could not load workspace status: ${esc(state.workspaceError)}. Click Reload to retry.</div>`;
  } else if (state.serverPopTab === "mcp") {
    const list = ws?.mcp_servers ?? [];
    body = list.length
      ? list
          .map(
            (m) => `<div class="ctx-stat" style="display:flex;justify-content:space-between;align-items:center;gap:8px;">
              <div style="min-width:0;">
                <div style="font-size:12px;color:var(--text-primary);font-family:var(--font-mono);">${esc(m.name)}</div>
                <div style="font-size:11px;color:var(--text-muted);overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">${esc(m.transport)} · ${esc(m.target)}</div>
              </div>
              <span class="status-dot ${m.enabled ? "online" : ""}" title="${esc(m.status)}" aria-label="${esc(m.status)}"></span>
            </div>`,
          )
          .join("")
      : `<div class="state-msg">No MCP servers configured. Add <code>mcp_servers</code> to <code>ditch.json</code> in your workspace root and click Reload.</div>`;
  } else if (state.serverPopTab === "lsp") {
    const list = ws?.lsp_servers ?? [];
    body = list.length
      ? list
          .map(
            (l) => `<div class="ctx-stat" style="display:flex;justify-content:space-between;align-items:center;gap:8px;">
              <div style="min-width:0;">
                <div style="font-size:12px;color:var(--text-primary);font-family:var(--font-mono);">${esc(l.name)}</div>
                <div style="font-size:11px;color:var(--text-muted);overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">${esc(l.transport)} · ${esc(l.target)}</div>
              </div>
              <span class="status-dot ${l.enabled ? "online" : ""}" title="${esc(l.status)}" aria-label="${esc(l.status)}"></span>
            </div>`,
          )
          .join("")
      : `<div class="state-msg">No language servers attached. Configure <code>lsp_servers</code> in <code>ditch.json</code> and click Reload.</div>`;
  } else if (state.serverPopTab === "engine") {
    const eng = tel?.engine;
    const caps = eng?.capabilities;
    const capItems: [string, boolean][] = [
      ["AVX2", Boolean(caps?.has_avx2)],
      ["AVX-512", Boolean(caps?.has_avx512)],
      ...(caps?.has_f16c ? [["F16C", true] as [string, boolean]] : []),
      ["NEON", Boolean(caps?.has_neon)],
      ["Vulkan", Boolean(caps?.has_vulkan)],
      ["MLX", Boolean(caps?.has_mlx)],
      ["NPU", Boolean(caps?.has_npu)],
    ];
    body = `
      <div class="ctx-grid">
        <div class="ctx-stat"><div class="ctx-stat-k">Backend</div><div class="ctx-stat-v">${esc(eng?.active_backend ?? state.config?.engine_backend ?? "auto")}</div></div>
        <div class="ctx-stat"><div class="ctx-stat-k">Threads</div><div class="ctx-stat-v">${eng?.worker_threads ?? tel?.cpu_cores ?? "--"}</div></div>
        <div class="ctx-stat"><div class="ctx-stat-k">Power</div><div class="ctx-stat-v">${esc(eng?.power_mode ?? state.config?.power_mode ?? "balanced")}</div></div>
        <div class="ctx-stat"><div class="ctx-stat-k">Bottleneck</div><div class="ctx-stat-v">${esc(eng?.bottleneck ?? "idle")}</div></div>
        <div class="ctx-stat"><div class="ctx-stat-k">KV Quant</div><div class="ctx-stat-v">${esc(eng?.kv_quant ?? state.config?.kv_quant ?? "f32")}</div></div>
        <div class="ctx-stat"><div class="ctx-stat-k">Reserve</div><div class="ctx-stat-v">${state.config?.memory_reserve_mb ?? 512} MB</div></div>
      </div>
      <div style="font-size:11px;color:var(--text-muted);text-transform:uppercase;letter-spacing:0.04em;">Capabilities</div>
      <div class="cap-list">
        ${capItems.map(([label, on]) => `<span class="cap-tag ${on ? "on" : ""}">${esc(label)}: ${on ? "yes" : "no"}</span>`).join("")}
      </div>
      <div style="font-size:11px;color:var(--text-muted);text-transform:uppercase;letter-spacing:0.04em;">Stage Timings</div>
      <div class="engine-timings">
        <div class="timing-cell"><div class="k">IO</div><div class="v">${fmtNs(eng?.io_ns ?? 0)}</div></div>
        <div class="timing-cell"><div class="k">CPU</div><div class="v">${fmtNs(eng?.cpu_ns ?? 0)}</div></div>
        <div class="timing-cell"><div class="k">VK</div><div class="v">${fmtNs(eng?.vk_ns ?? 0)}</div></div>
        <div class="timing-cell"><div class="k">NPU</div><div class="v">${fmtNs(eng?.npu_ns ?? 0)}</div></div>
        <div class="timing-cell"><div class="k">SYNC</div><div class="v">${fmtNs(eng?.sync_ns ?? 0)}</div></div>
      </div>
    `;
  } else {
    const plugins = ws?.plugins ?? [];
    const skills = ws?.skills ?? [];
    body = `
      <div style="font-size:11px;color:var(--text-muted);text-transform:uppercase;letter-spacing:0.04em;">Plugins (${plugins.length})</div>
      ${plugins.length ? plugins.map((p) => `<div class="ctx-stat" style="font-family:var(--font-mono);font-size:12px;">${esc(p)}</div>`).join("") : `<div class="state-msg">No plugins registered in <code>ditch.json</code>.</div>`}
      <div style="font-size:11px;color:var(--text-muted);text-transform:uppercase;letter-spacing:0.04em;margin-top:6px;">Skills (${skills.length})</div>
      ${skills.length ? skills.map((s) => `<div class="ctx-stat"><div style="font-family:var(--font-mono);font-size:12px;">${esc(s.name)}</div><div style="font-size:11px;color:var(--text-muted);">${esc(s.description || s.path)}</div></div>`).join("") : `<div class="state-msg">No skills found in <code>.agents/skills/</code>.</div>`}
    `;
  }

  return `
    <div class="popover" role="dialog" aria-label="Server status">
      <div class="popover-head">
        <div style="display:flex;gap:4px;">
          ${(["mcp", "lsp", "plugins", "engine"] as ServerPopTab[])
            .map(
              (t) =>
                `<button type="button" class="inspector-tab ${state.serverPopTab === t ? "active" : ""}" data-srv-tab="${t}">${t === "engine" ? "Engine" : t.toUpperCase()}</button>`,
            )
            .join("")}
        </div>
        <button type="button" class="btn" id="btn-reload-ws" style="min-height:26px;padding:2px 8px;font-size:11px;">Reload</button>
      </div>
      <div class="popover-body">
        <div class="ctx-stat" style="font-size:11.5px;display:flex;justify-content:space-between;align-items:center;">
          <span>Inference Endpoint</span>
          <span class="${tel?.inference_reachable ? "status-ok" : "status-warn"}" style="font-family:var(--font-mono);">${tel?.inference_reachable ? "reachable" : "unreachable"}</span>
        </div>
        <div class="ctx-stat" style="font-size:11.5px;display:flex;justify-content:space-between;align-items:center;">
          <span>AGENTS.md</span>
          <span style="font-family:var(--font-mono);color:var(--text-secondary);">${ws?.agents_md_present ? "loaded" : "missing (/init)"}</span>
        </div>
        ${body}
      </div>
    </div>
  `;
}

function renderSidebar(): string {
  const filtered = state.search
    ? state.sessions.filter((s) => s.title.toLowerCase().includes(state.search.toLowerCase()))
    : state.sessions;

  return `
    <aside class="sidebar ${state.sidebarOpen ? "" : "hidden"}" aria-label="Sessions">
      <div class="sidebar-top">
        <span class="brand">${MARK_SVG}<span>ditch<span style="color:var(--brand-dot);">.</span>dGPU</span></span>
        <button type="button" class="btn" id="btn-new-session" style="min-height:26px;padding:2px 8px;">New</button>
      </div>
      <div class="sidebar-search">
        <label class="sr-only" for="session-search">Search sessions</label>
        <input id="session-search" type="search" placeholder="Search sessions" value="${esc(state.search)}" />
      </div>
      <div class="sidebar-section-label">Sessions</div>
      <div class="session-list">
        ${
          state.sessionsLoading
            ? `<div class="state-msg">Loading sessions...</div>`
            : state.sessionsError
            ? `<div class="state-msg err">Failed to load sessions: ${esc(state.sessionsError)}. Start ditchd and refresh.</div>`
            : filtered.length === 0
            ? `<div class="state-msg">${state.search ? `No sessions match "${esc(state.search)}". Clear the search filter.` : "No sessions yet. Send a prompt from the home composer."}</div>`
            : filtered
                .map(
                  (s) => `
                <button type="button" class="session-item ${state.activeId === s.id ? "active" : ""}" data-sid="${s.id}">
                  <span class="session-title">${esc(s.title)}</span>
                </button>`,
                )
                .join("")
        }
      </div>
      <div class="sidebar-foot">
        <div class="hw-bars" id="hw-grid" title="Thin-laptop hardware telemetry">
          ${hwGridHtml()}
        </div>
        <button type="button" class="engine-status-btn" id="btn-engine-status" title="Open Built-in Engine settings">${esc(engineStatusLine())}</button>
      </div>
    </aside>
  `;
}

function renderHomeCanvas(): string {
  const folderName = projectBaseName(state.projectRoot);
  const branch = state.git.is_repo ? state.git.branch || "detached" : "No Git";
  const selected = selectedDiscoveredModel();
  const modelsStrip = !state.modelsDir
    ? `<div class="home-models-strip">
        <span>No models folder set.</span>
        <button type="button" class="btn" id="btn-home-choose-models-dir" style="min-height:26px;padding:2px 10px;font-size:11.5px;">Choose models folder</button>
      </div>`
    : selected
    ? `<div class="home-models-strip">
        <span><span class="mono">${esc(selected.name)}</span> · ${esc(selected.family || selected.architecture)} · <span class="residency-tag ${residencyClass(selected.residency_policy)}">${esc(residencyLabel(selected.residency_policy))}</span></span>
        <button type="button" class="btn" id="btn-home-choose-models-dir" style="min-height:26px;padding:2px 10px;font-size:11.5px;">Model library</button>
      </div>`
    : `<div class="home-models-strip">
        <span>${state.discoveredModels.length} GGUF model${state.discoveredModels.length === 1 ? "" : "s"} in <span class="mono">${esc(projectBaseName(state.modelsDir))}</span></span>
        <button type="button" class="btn" id="btn-home-choose-models-dir" style="min-height:26px;padding:2px 10px;font-size:11.5px;">Select model</button>
      </div>`;
  return `
    <div class="home-canvas">
      <div class="home-wordmark">
        ${MARK_SVG}
        <span>ditch<span class="accent-part">.dGPU</span></span>
      </div>
      <div class="home-composer-shell">
        ${state.error ? `<div class="msg msg-error" style="margin-bottom:12px;">${esc(state.error)}</div>` : ""}
        ${renderComposerCard(true)}
        ${modelsStrip}
        <div class="home-footer-strip">
          <button type="button" class="context-chip" id="btn-open-projects" title="Switch or add workspace project">
            ${FOLDER_SVG}<span>${esc(folderName)}</span>
          </button>
          <div style="display:flex;align-items:center;gap:6px;">
            <button type="button" class="context-chip ${state.git.is_repo ? "" : "badge-muted"}" id="btn-git-branch" title="${state.git.is_repo ? "View git changes" : "Initialize git repository"}">
              ${BRANCH_SVG}<span>${esc(branch)}${state.git.changes.length ? ` (${state.git.changes.length})` : ""}</span>
            </button>
          </div>
        </div>
      </div>
    </div>
  `;
}

function renderActiveTranscript(): string {
  const session = state.active!;
  const changedCount = state.git.changes.length;
  const ctxPct = state.contextTel?.usage_percent ?? 0;

  return `
    <section class="transcript" id="transcript" aria-live="polite">
      <div class="transcript-inner">
        ${state.error ? `<div class="msg msg-error">Error: ${esc(state.error)}</div>` : ""}
        ${session.messages
          .filter((m) => m.role === "user" || m.role === "assistant" || m.role === "system")
          .map((m) => {
            if (m.role === "system") {
              return `<article class="msg msg-system"><div class="msg-head"><span class="msg-role">Context Checkpoint</span></div><div class="msg-body">${renderMarkdown(m.content)}</div></article>`;
            }
            if (m.role === "user") {
              return `<article class="msg msg-user"><div class="msg-head"><span class="msg-role">You</span><span>${fmtTime(m.created_at_unix_ms)}</span></div><div class="msg-body">${renderMarkdown(m.content)}</div></article>`;
            }
            const metaBits = [
              m.meta.model,
              m.meta.tokens_per_sec ? `${m.meta.tokens_per_sec.toFixed(1)} tok/s` : null,
              m.meta.duration_ms ? `${(m.meta.duration_ms / 1000).toFixed(1)}s` : null,
            ]
              .filter(Boolean)
              .join(" · ");
            const body = m.parts
              .map((p) => {
                if (p.kind === "text") return `<div class="msg-body">${renderMarkdown(p.text)}</div>`;
                if (p.kind === "reasoning") {
                  if (!state.prefs.showReasoning) return "";
                  return `<details class="thinking"><summary><span>Reasoning</span><span style="color:var(--text-muted);">${Math.ceil(p.text.length / 4)} tok</span></summary><pre class="tool-body">${esc(p.text)}</pre></details>`;
                }
                if (p.kind === "error") return `<div style="color:var(--error);margin-top:6px;font-size:12.5px;">${esc(p.message)}</div>`;
                const openAttr = p.diff || (state.prefs.expandShellTools && p.name === "run_command") ? " open" : "";
                return `<details class="tool-card"${openAttr}>
                  <summary><span>${esc(p.name)}</span><span class="${statusClass(p.status)}">${esc(p.status)}${p.duration_ms ? ` · ${p.duration_ms}ms` : ""}</span></summary>
                  ${p.diff ? `<div class="tool-body">${renderDiffWithLines(p.diff)}</div>` : p.output ? `<pre class="tool-body">${esc(p.output)}</pre>` : ""}
                </details>`;
              })
              .join("");
            return `<article class="msg"><div class="msg-head"><span class="msg-role">Assistant</span><span class="msg-head-right"><span>${esc(metaBits)}</span><button type="button" class="copy-btn msg-copy-btn" data-copy-msg="${esc(m.id)}" aria-label="Copy assistant message">Copy</button></span></div>${body}</article>`;
          })
          .join("")}
        ${
          state.busy || state.streamingText || state.liveTools.size > 0
            ? `<article class="msg" id="live-stream-msg">${liveStreamInnerHtml()}</article>`
            : ""
        }
        ${
          changedCount > 0 && !state.busy
            ? `<div class="summary-strip">
                <span>${changedCount} changed file${changedCount === 1 ? "" : "s"} in workspace</span>
                <button type="button" class="btn" id="btn-review-changes" style="min-height:26px;padding:2px 8px;font-size:11px;">Review changes</button>
              </div>`
            : ""
        }
      </div>
    </section>
    <div class="docked-composer-wrap">
      <div class="docked-composer-inner">
        ${renderComposerCard(false)}
        <div class="composer-meta-row">
          <span>${esc(projectBaseName(state.projectRoot))} · ${esc(state.git.is_repo ? state.git.branch || "detached" : "No Git")}</span>
          <button type="button" class="ctx-meter-btn" id="btn-open-context" title="Inspect context usage breakdown">
            <span class="ctx-meter-track" aria-hidden="true"><span class="ctx-meter-fill" style="width:${Math.min(100, ctxPct).toFixed(1)}%;"></span></span>
            <span>${ctxPct.toFixed(1)}% ctx</span>
          </button>
        </div>
      </div>
    </div>
  `;
}

function renderInspector(): string {
  if (!state.inspectorOpen || !state.prefs.showFileTree) return "";
  const changes = state.git.changes;
  const q = state.fileFilter.toLowerCase();
  const filteredChanges = q ? changes.filter((c) => c.path.toLowerCase().includes(q)) : changes;
  const filteredFiles = (q ? state.files.filter((f) => f.toLowerCase().includes(q)) : state.files).slice(0, 120);

  let body = "";
  if (state.inspectorTab === "files") {
    body = `
      <label class="sr-only" for="inspector-file-filter">Filter files</label>
      <input class="input" id="inspector-file-filter" placeholder="Filter files" value="${esc(state.fileFilter)}" />
      ${
        state.selectedFile
          ? `<div class="code-viewer">
              <div class="code-viewer-head">
                <span style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">${esc(state.selectedFile)}</span>
                <button type="button" class="btn" id="btn-close-file-preview" aria-label="Close preview" style="min-height:22px;padding:0 6px;font-size:11px;"><span aria-hidden="true">×</span></button>
              </div>
              <div style="padding:6px 0;">
                ${state.selectedFileIsDiff ? renderDiffWithLines(state.selectedFileContent || "(no diff)") : renderCodeWithLines(state.selectedFileContent)}
              </div>
            </div>`
          : ""
      }
      <div class="sidebar-section-label" style="padding:4px 2px;">Git Changes (${changes.length})</div>
      ${
        !state.git.is_repo
          ? `<div style="font-size:12px;color:var(--text-muted);display:flex;align-items:center;justify-content:space-between;gap:8px;">
              <span>No Git repository</span>
              <button type="button" class="btn" id="btn-git-init-inline" style="min-height:26px;padding:2px 8px;font-size:11px;">git init</button>
            </div>`
          : filteredChanges.length === 0
          ? `<div class="state-msg">${q ? `No changed files match "${esc(state.fileFilter)}".` : "Working tree clean."}</div>`
          : filteredChanges
              .map(
                (c) => `<button type="button" class="file-row ${state.selectedFile === c.path && state.selectedFileIsDiff ? "active" : ""}" data-diff-path="${esc(c.path)}">
                  <span style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">${esc(c.path)}</span>
                  <span class="file-badge badge-${esc(c.status)}">${esc(c.status)}</span>
                </button>`,
              )
              .join("")
      }
      <div class="sidebar-section-label" style="padding:8px 2px 2px;">Project Files (${state.files.length})</div>
      <div>
        ${
          state.filesLoading
            ? `<div class="state-msg">Loading project files...</div>`
            : state.filesError
            ? `<div class="state-msg err">Could not load files: ${esc(state.filesError)}. Click Refresh to retry.</div>`
            : filteredFiles.length === 0
            ? `<div class="state-msg">${q ? `No files match "${esc(state.fileFilter)}". Clear filter to view all files.` : "No files found in workspace root."}</div>`
            : filteredFiles
                .map(
                  (f) => `<button type="button" class="file-row ${state.selectedFile === f && !state.selectedFileIsDiff ? "active" : ""}" data-open-file="${esc(f)}">
                    <span style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">${esc(f)}</span>
                  </button>`,
                )
                .join("")
        }
      </div>
    `;
  } else {
    const c = state.contextTel;
    const totalBd = (c?.breakdown_assistant_tokens ?? 0) + (c?.breakdown_tool_tokens ?? 0) + (c?.breakdown_other_tokens ?? 0);
    const pct = (v: number) => (totalBd > 0 ? ((v / totalBd) * 100).toFixed(1) : "0");
    body = c
      ? `
      <div style="display:flex;justify-content:space-between;align-items:center;">
        <span style="font-size:12px;color:var(--text-secondary);">Usage: <strong style="color:var(--accent-soft);font-family:var(--font-mono);">${c.usage_percent.toFixed(1)}%</strong></span>
        <button type="button" class="btn" id="btn-compact-now" style="min-height:24px;padding:2px 8px;font-size:11px;">/compact</button>
      </div>
      <div class="breakdown-bar">
        <span class="bd-assistant" style="width:${pct(c.breakdown_assistant_tokens)}%;"></span>
        <span class="bd-tools" style="width:${pct(c.breakdown_tool_tokens)}%;"></span>
        <span class="bd-other" style="width:${pct(c.breakdown_other_tokens)}%;"></span>
      </div>
      <div class="bd-legend">
        <span><span style="color:var(--accent);">●</span> Assistant ${fmtNum(c.breakdown_assistant_tokens)}</span>
        <span><span style="color:var(--warning);">●</span> Tools ${fmtNum(c.breakdown_tool_tokens)}</span>
        <span><span style="color:var(--status-online);">●</span> Other ${fmtNum(c.breakdown_other_tokens)}</span>
      </div>
      <div class="ctx-grid">
        <div class="ctx-stat"><div class="ctx-stat-k">Session</div><div class="ctx-stat-v">${esc(c.session_id.slice(0, 8))}</div></div>
        <div class="ctx-stat"><div class="ctx-stat-k">Engine</div><div class="ctx-stat-v">ditch-engine://local</div></div>
        <div class="ctx-stat"><div class="ctx-stat-k">Model</div><div class="ctx-stat-v">${esc(c.model)}</div></div>
        <div class="ctx-stat"><div class="ctx-stat-k">Context Limit</div><div class="ctx-stat-v">${fmtNum(c.context_limit)}</div></div>
        <div class="ctx-stat"><div class="ctx-stat-k">Messages</div><div class="ctx-stat-v">${c.message_count}</div></div>
        <div class="ctx-stat"><div class="ctx-stat-k">Assistant Msgs</div><div class="ctx-stat-v">${c.assistant_messages}</div></div>
        <div class="ctx-stat"><div class="ctx-stat-k">Input Tokens</div><div class="ctx-stat-v">${fmtNum(c.input_tokens)}</div></div>
        <div class="ctx-stat"><div class="ctx-stat-k">Output Tokens</div><div class="ctx-stat-v">${fmtNum(c.output_tokens)}</div></div>
        <div class="ctx-stat"><div class="ctx-stat-k">Reasoning</div><div class="ctx-stat-v">${fmtNum(c.reasoning_tokens)}</div></div>
        <div class="ctx-stat"><div class="ctx-stat-k">Cache (R/W)</div><div class="ctx-stat-v">${fmtNum(c.cache_read_tokens)}/${fmtNum(c.cache_write_tokens)}</div></div>
        <div class="ctx-stat"><div class="ctx-stat-k">Total Cost</div><div class="ctx-stat-v">$${c.total_cost_usd.toFixed(4)}</div></div>
        <div class="ctx-stat"><div class="ctx-stat-k">Compactions</div><div class="ctx-stat-v">${c.compacted_count}</div></div>
        <div class="ctx-stat"><div class="ctx-stat-k">Created</div><div class="ctx-stat-v">${fmtTime(c.created_at_unix_ms)}</div></div>
        <div class="ctx-stat"><div class="ctx-stat-k">Last Activity</div><div class="ctx-stat-v">${fmtTime(c.updated_at_unix_ms)}</div></div>
      </div>
      <details class="tool-card"${state.showRawMessages ? " open" : ""}>
        <summary id="toggle-raw-msgs"><span>Raw messages (${state.active?.messages.length ?? 0})</span></summary>
        <pre class="tool-body">${esc(JSON.stringify(state.active?.messages ?? [], null, 2))}</pre>
      </details>
      `
      : `<div style="font-size:12px;color:var(--text-muted);">Open or start a session to inspect context telemetry.</div>`;
  }

  return `
    <aside class="inspector" aria-label="Inspector">
      <div class="inspector-tabs">
        <button type="button" class="inspector-tab ${state.inspectorTab === "files" ? "active" : ""}" data-insp-tab="files">Files (${changes.length})</button>
        <button type="button" class="inspector-tab ${state.inspectorTab === "context" ? "active" : ""}" data-insp-tab="context">Context</button>
        <button type="button" class="icon-btn" id="btn-refresh-inspector" style="margin-left:auto;" title="Refresh" aria-label="Refresh inspector"><span aria-hidden="true">↻</span></button>
      </div>
      <div class="inspector-body">${body}</div>
    </aside>
  `;
}

function renderTerminalDrawer(): string {
  const activeTab = state.termTabs.find((t) => t.id === state.activeTermId) ?? state.termTabs[0];
  return `
    <div class="terminal-drawer ${state.terminalOpen ? "" : "hidden"}" aria-label="Integrated terminal">
      <div class="terminal-head">
        <div class="terminal-tabs">
          ${state.termTabs
            .map(
              (t) =>
                `<button type="button" class="inspector-tab ${t.id === activeTab.id ? "active" : ""}" data-term-tab="${t.id}">${esc(t.title)}</button>`,
            )
            .join("")}
          <button type="button" class="icon-btn" id="btn-add-term-tab" title="New terminal tab" aria-label="New terminal tab"><span aria-hidden="true">+</span></button>
        </div>
        <div style="display:flex;align-items:center;gap:6px;font-size:11px;color:var(--text-muted);font-family:var(--font-mono);">
          <span>${esc(projectBaseName(state.projectRoot))}</span>
          <button type="button" class="icon-btn" id="btn-close-terminal" title="Hide terminal" aria-label="Hide terminal"><span aria-hidden="true">×</span></button>
        </div>
      </div>
      <div class="terminal-out" id="terminal-out">
        ${
          activeTab.entries.length === 0
            ? `<div style="color:var(--text-muted);">Shell ready (${esc(state.prefs.terminalShell)}). Anchored to ${esc(state.projectRoot)}</div>`
            : activeTab.entries
                .map(
                  (e) =>
                    `<div style="margin-bottom:8px;"><div class="terminal-cmd">$ ${esc(e.cmd)} <span style="color:var(--text-muted);font-size:10.5px;">(exit ${e.exitCode} · ${e.durationMs}ms)</span></div><div class="${e.exitCode !== 0 ? "terminal-err" : ""}">${esc(e.output)}</div></div>`,
                )
                .join("")
        }
      </div>
      <div class="terminal-input-row">
        <span style="color:var(--text-secondary);" aria-hidden="true">$</span>
        <label class="sr-only" for="terminal-input">Terminal command</label>
        <input id="terminal-input" placeholder="${activeTab.busy ? "Running..." : "Type a command and press Enter"}" value="${esc(activeTab.input)}" ${activeTab.busy ? "disabled" : ""} />
      </div>
    </div>
  `;
}

function renderApprovalModal(req: PendingApproval): string {
  return `
    <div class="modal-backdrop" role="dialog" aria-modal="true" aria-label="Approval required">
      <div class="modal">
        <h2>Approval required: ${esc(req.summary)}</h2>
        <div style="font-size:11.5px;font-family:var(--font-mono);color:var(--text-muted);">Tool: ${esc(req.tool_name)} · SHA-256: ${esc(req.args_sha256.slice(0, 16))}</div>
        ${req.diff_preview ? `<div class="tool-body" style="border:1px solid var(--border);border-radius:8px;">${renderDiffWithLines(req.diff_preview)}</div>` : `<pre class="tool-body" style="border:1px solid var(--border);border-radius:8px;">${esc(req.args_json)}</pre>`}
        <div class="modal-actions">
          <button type="button" class="btn btn-danger" id="btn-deny-approval">Deny</button>
          <button type="button" class="btn btn-primary" id="btn-allow-approval">Approve once</button>
        </div>
      </div>
    </div>`;
}

function renderSettingsModal(): string {
  const p = state.prefs;
  const sw = (id: string, on: boolean, label: string) =>
    `<button type="button" class="switch ${on ? "on" : ""}" data-switch="${id}" role="switch" aria-checked="${on}" aria-label="${esc(label)}"></button>`;

  let heading = "General";
  let content = "";
  if (state.settingsTab === "general") {
    heading = "General";
    content = `
      <div class="setting-row"><div><div class="setting-label">New layout</div><div class="setting-desc">Multi-tabbed session header and centered home canvas</div></div>${sw("newLayout", p.newLayout, "New layout")}</div>
      <div class="setting-row"><div><label class="setting-label" for="pref-language">Language</label><div class="setting-desc">Interface display language</div></div>
        <select class="pill-select" id="pref-language"><option ${p.language === "English" ? "selected" : ""}>English</option></select>
      </div>
      <div class="setting-row"><div><div class="setting-label">Auto-accept permissions</div><div class="setting-desc">Automatically approve file writes and shell commands without prompting</div></div>${sw("autoAccept", p.autoAccept, "Auto-accept permissions")}</div>
      <div class="setting-row"><div><label class="setting-label" for="pref-shell">Terminal shell</label><div class="setting-desc">Shell used by the integrated bottom terminal drawer</div></div>
        <select class="pill-select" id="pref-shell">
          ${["auto", "bash", "sh", "zsh"].map((sh) => `<option value="${sh}" ${p.terminalShell === sh ? "selected" : ""}>${sh === "auto" ? "Auto (Default)" : sh}</option>`).join("")}
        </select>
      </div>
      <div class="setting-row"><div><div class="setting-label">Show reasoning summaries</div><div class="setting-desc">Display collapsible reasoning blocks on assistant messages</div></div>${sw("showReasoning", p.showReasoning, "Show reasoning summaries")}</div>
      <div class="setting-row"><div><div class="setting-label">Expand shell tool parts</div><div class="setting-desc">Keep shell command outputs expanded by default in the transcript</div></div>${sw("expandShellTools", p.expandShellTools, "Expand shell tool parts")}</div>
    `;
  } else if (state.settingsTab === "display") {
    heading = "Display";
    content = `
      <div class="setting-row"><div><div class="setting-label">Theme</div><div class="setting-desc">Charcoal dark canvas or light paper surface</div></div>
        <button type="button" class="btn" id="btn-theme-toggle">${p.theme === "dark" ? "Dark" : "Light"}</button>
      </div>
      <div class="setting-row"><div><div class="setting-label">Pinch to zoom</div><div class="setting-desc">Allow Ctrl/trackpad zoom scaling inside the workspace</div></div>${sw("pinchToZoom", p.pinchToZoom, "Pinch to zoom")}</div>
      <div class="setting-row"><div><div class="setting-label">Zoom level</div><div class="setting-desc">Current UI scale: ${Math.round(state.zoom * 100)}%</div></div>
        <div style="display:flex;gap:6px;">
          <button type="button" class="btn" id="btn-zoom-out" aria-label="Zoom out">-</button>
          <button type="button" class="btn" id="btn-zoom-reset" aria-label="Reset zoom to 100%">100%</button>
          <button type="button" class="btn" id="btn-zoom-in" aria-label="Zoom in">+</button>
        </div>
      </div>
    `;
  } else if (state.settingsTab === "advanced") {
    heading = "Advanced";
    content = `
      <div class="setting-row"><div><div class="setting-label">File tree</div><div class="setting-desc">Enable the right-side Files / Git Changes inspector panel</div></div>${sw("showFileTree", p.showFileTree, "File tree")}</div>
      <div class="setting-row"><div><div class="setting-label">Command palette</div><div class="setting-desc">Show command palette button in the title bar</div></div>${sw("showCommandPalette", p.showCommandPalette, "Command palette")}</div>
      <div class="setting-row"><div><div class="setting-label">Server status</div><div class="setting-desc">Show server / MCP status button in the title bar</div></div>${sw("showServerStatus", p.showServerStatus, "Server status")}</div>
      <div class="setting-row"><div><div class="setting-label">Show agent</div><div class="setting-desc">Show Build / Plan agent selector inside the composer</div></div>${sw("showAgent", p.showAgent, "Show agent")}</div>
    `;
  } else if (state.settingsTab === "shortcuts") {
    heading = "Shortcuts";
    content = `
      ${SHORTCUTS.map((s) => `<div class="setting-row"><span class="setting-label">${esc(s.label)}</span><code style="font-family:var(--font-mono);font-size:12px;color:var(--text-primary);">${esc(s.keys)}</code></div>`).join("")}
    `;
  } else if (state.settingsTab === "servers") {
    heading = "Built-in Engine & Pairing";
    const backend = state.config?.engine_backend ?? "auto";
    const powerMode = state.config?.power_mode ?? "balanced";
    const kvQuant = state.config?.kv_quant ?? "f32";
    const doryLoops = Math.min(4, Math.max(1, state.config?.dory_loops ?? 1));
    const memReserve = state.config?.memory_reserve_mb ?? 512;
    const ssdOffload = Boolean(state.config?.ssd_offload);
    const modelsDirVal = state.modelsDirInput || state.modelsDir || state.config?.models_dir || "";
    content = `
      ${state.settingsError ? `<div class="msg msg-error">${esc(state.settingsError)}</div>` : ""}
      <div class="field">
        <label for="cfg-models-dir">Models folder</label>
        <div class="model-dir-bar">
          <input id="cfg-models-dir" value="${esc(modelsDirVal)}" placeholder="/absolute/path/to/gguf-models" style="flex:1;font-family:var(--font-mono);" />
          <button type="button" class="btn" id="btn-cfg-scan-models" ${state.modelsDirLoading ? "disabled" : ""}>${state.modelsDirLoading ? "Scanning..." : "Scan"}</button>
        </div>
        ${state.modelsDirError ? `<div class="state-msg err" style="padding:2px 0;">${esc(state.modelsDirError)}</div>` : state.modelsDir ? `<div style="font-size:11px;color:var(--text-muted);">${state.discoveredModels.length} GGUF model${state.discoveredModels.length === 1 ? "" : "s"} found.</div>` : ""}
      </div>
      <div class="field">
        <label for="cfg-engine-endpoint">Inference endpoint (locked to built-in engine)</label>
        <input id="cfg-engine-endpoint" value="ditch-engine://local" readonly aria-readonly="true" style="font-family:var(--font-mono);color:var(--text-muted);" />
      </div>
      <div class="field">
        <label for="cfg-model">Default model</label>
        <input id="cfg-model" value="${esc(state.config?.model ?? state.model)}" />
      </div>
      <div class="field">
        <label for="cfg-context-limit">Context limit (tokens)</label>
        <input id="cfg-context-limit" type="number" min="256" value="${state.config?.context_limit ?? 128000}" />
      </div>
      <div class="field">
        <label for="cfg-engine-backend">Engine backend</label>
        <select id="cfg-engine-backend">
          ${(["auto", "cpu", "vulkan", "mlx", "npu"] as const)
            .map((b) => `<option value="${b}" ${backend === b ? "selected" : ""}>${b}</option>`)
            .join("")}
        </select>
      </div>
      <div class="field">
        <label for="cfg-power-mode">Power mode</label>
        <select id="cfg-power-mode">
          ${(["performance", "balanced", "battery", "quiet"] as const)
            .map((m) => `<option value="${m}" ${powerMode === m ? "selected" : ""}>${m}</option>`)
            .join("")}
        </select>
      </div>
      <div class="field">
        <label for="cfg-kv-quant">KV cache precision</label>
        <select id="cfg-kv-quant">
          ${(["f32", "f16", "q8_0"] as KvQuant[])
            .map((q) => `<option value="${q}" ${kvQuant === q ? "selected" : ""}>${q}</option>`)
            .join("")}
        </select>
      </div>
      <div class="field">
        <label for="cfg-dory-loops">Dory loop count (1 to 4)</label>
        <input id="cfg-dory-loops" type="number" min="1" max="4" step="1" value="${doryLoops}" />
      </div>
      <div class="field">
        <label for="cfg-memory-reserve">Memory reserve (MB)</label>
        <input id="cfg-memory-reserve" type="number" min="0" step="128" value="${memReserve}" />
      </div>
      <div class="setting-row">
        <div>
          <label class="setting-label" for="cfg-ssd-offload">SSD offload</label>
          <div class="setting-desc">Stream weights that exceed available RAM from local storage</div>
        </div>
        <input id="cfg-ssd-offload" type="checkbox" ${ssdOffload ? "checked" : ""} />
      </div>
      <div class="modal-actions" style="justify-content:flex-start;">
        <button type="button" class="btn btn-primary" id="btn-save-settings">Save engine settings</button>
        <button type="button" class="btn" id="btn-reset-engine-defaults">Reset defaults</button>
      </div>
      <div style="border-top:1px solid var(--border);padding-top:12px;margin-top:4px;">
        <div class="setting-label" style="margin-bottom:6px;">Android companion pairing</div>
        <button type="button" class="btn" id="btn-pair-start">Generate pairing code</button>
        ${
          state.pairInfo
            ? `<div class="pair-box" style="margin-top:8px;text-align:center;">
                ${state.pairInfo.qr_svg ? `<div style="display:inline-block;background:#fff;padding:10px;border-radius:6px;margin-bottom:8px;">${state.pairInfo.qr_svg}</div><br/>` : ""}
                <span>Scan with your phone camera to connect instantly.</span><br/>
                Code: <strong>${esc(state.pairInfo.code)}</strong> · ${esc(state.pairInfo.suggested_url)}<br/>
                <span style="color:var(--text-muted);">Expires in 5 minutes.</span>
              </div>`
            : ""
        }
        ${
          state.devices.length
            ? `<div style="margin-top:8px;display:flex;flex-direction:column;gap:4px;">${state.devices
                .map(
                  (d) =>
                    `<div style="display:flex;justify-content:space-between;align-items:center;font-size:12px;"><span>${esc(d.name)}</span><button type="button" class="btn btn-danger" data-revoke="${d.id}">Revoke</button></div>`,
                )
                .join("")}</div>`
            : ""
        }
      </div>
    `;
  } else if (state.settingsTab === "providers") {
    heading = "Built-in Engine";
    const backend = state.config?.engine_backend ?? "auto";
    const powerMode = state.config?.power_mode ?? "balanced";
    const doryLoops = Math.min(4, Math.max(1, state.config?.dory_loops ?? 1));
    const memReserve = state.config?.memory_reserve_mb ?? 512;
    const ssdOffload = Boolean(state.config?.ssd_offload);
    content = `
      <div style="font-size:12px;color:var(--text-muted);">Inference is locked to the local built-in ditch-engine. External API providers are disabled.</div>
      <div class="ctx-stat" style="display:flex;justify-content:space-between;align-items:center;gap:10px;">
        <div style="min-width:0;">
          <div style="font-weight:500;font-size:13px;">ditch-engine <span style="color:var(--text-muted);font-size:11px;">(built-in local)</span></div>
          <div style="font-family:var(--font-mono);font-size:11px;color:var(--text-muted);overflow:hidden;text-overflow:ellipsis;">ditch-engine://local</div>
          <div style="font-size:11px;color:var(--text-muted);margin-top:4px;font-variant-numeric:tabular-nums;">Backend: ${esc(backend)} · Power: ${esc(powerMode)} · Loops: ${doryLoops} · Reserve: ${memReserve} MB · SSD offload: ${ssdOffload ? "on" : "off"}</div>
        </div>
        <div style="display:flex;align-items:center;gap:8px;flex-shrink:0;">
          <span class="status-dot online" aria-hidden="true"></span>
          <span style="font-size:11px;color:var(--success);">Active</span>
          <button type="button" class="btn" data-set-tab="servers" style="min-height:26px;padding:2px 8px;font-size:11px;">Configure</button>
        </div>
      </div>
    `;
  } else {
    heading = "Models";
    content = `
      <div style="font-size:12px;color:var(--text-muted);">Active model: <code style="color:var(--text-primary);">${esc(state.model)}</code></div>
      <div class="palette-list">
        ${
          state.modelsLoading
            ? `<div class="state-msg">Loading available models...</div>`
            : state.modelsError
            ? `<div class="state-msg err">Could not load models: ${esc(state.modelsError)}. Check Built-in Engine settings in Servers.</div>`
            : state.models.length
            ? state.models
                .map(
                  (m) =>
                    `<button type="button" class="palette-item" data-model="${esc(m.id)}"><span>${esc(m.id)}</span><span style="color:var(--text-muted);font-size:11px;">${esc(m.provider)}</span></button>`,
                )
                .join("")
            : `<div class="state-msg">No models reported by ditch-engine yet. Check Built-in Engine settings in Servers.</div>`
        }
      </div>
    `;
  }

  return `
    <div class="modal-backdrop" id="modal-close">
      <div class="modal settings-modal" role="dialog" aria-modal="true" aria-label="Settings">
        <nav class="settings-nav" aria-label="Settings categories">
          <div class="settings-group">Desktop</div>
          ${(["general", "display", "advanced", "shortcuts"] as SettingsTab[])
            .map(
              (t) =>
                `<button type="button" class="settings-nav-btn ${state.settingsTab === t ? "active" : ""}" data-set-tab="${t}">${t[0].toUpperCase() + t.slice(1)}</button>`,
            )
            .join("")}
          <div class="settings-group">Server</div>
          ${(["servers", "providers", "models"] as SettingsTab[])
            .map(
              (t) =>
                `<button type="button" class="settings-nav-btn ${state.settingsTab === t ? "active" : ""}" data-set-tab="${t}">${t[0].toUpperCase() + t.slice(1)}</button>`,
            )
            .join("")}
          <div class="settings-nav-foot">Ditch dGPU · v${esc(state.version)}</div>
        </nav>
        <div class="settings-content">
          <div class="settings-content-head">
            <h2>${heading}</h2>
            <button type="button" class="btn" id="btn-modal-cancel" style="min-height:28px;padding:2px 10px;">Close</button>
          </div>
          ${content}
        </div>
      </div>
    </div>
  `;
}

function renderModal(): string {
  if (state.modal === "settings") return renderSettingsModal();

  if (state.modal === "palette") {
    const cmds = [
      { id: "new", label: "New session tab", hint: "Ctrl+N" },
      { id: "home", label: "Go to home canvas", hint: "" },
      { id: "terminal", label: "Toggle terminal drawer", hint: "/terminal" },
      { id: "compact", label: "Compact session context", hint: "/compact" },
      { id: "init", label: "Generate AGENTS.md", hint: "/init" },
      { id: "mode", label: "Switch Build / Plan mode", hint: "Tab" },
      { id: "models", label: "Select model", hint: "" },
      { id: "files", label: "Attach project file", hint: "" },
      { id: "projects", label: "Switch / add project folder", hint: "" },
      { id: "theme", label: "Toggle dark / light theme", hint: "" },
      { id: "settings", label: "Settings & companion pairing", hint: "" },
      ...(state.active ? [{ id: "delete", label: "Delete current session", hint: "" }] : []),
    ].filter((c) => !state.modalQuery || c.label.toLowerCase().includes(state.modalQuery.toLowerCase()));
    return `<div class="modal-backdrop" id="modal-close"><div class="modal" role="dialog" aria-modal="true" aria-label="Command palette">
      <h2>Command palette</h2>
      <div class="field"><label class="sr-only" for="modal-query">Filter commands</label><input id="modal-query" placeholder="Filter commands..." value="${esc(state.modalQuery)}" /></div>
      <div class="palette-list">${cmds.length ? cmds.map((c) => `<button type="button" class="palette-item" data-cmd="${c.id}"><span>${esc(c.label)}</span><span style="color:var(--text-muted);font-family:var(--font-mono);font-size:11px;">${esc(c.hint)}</span></button>`).join("") : `<div class="state-msg">No commands match "${esc(state.modalQuery)}".</div>`}</div>
      <div class="modal-actions"><button type="button" class="btn" id="btn-modal-cancel">Close</button></div>
    </div></div>`;
  }

  if (state.modal === "models") {
    const q = state.modalQuery.toLowerCase();
    const discovered = state.discoveredModels.filter(
      (m) =>
        !q ||
        m.name.toLowerCase().includes(q) ||
        m.family.toLowerCase().includes(q) ||
        m.relative_path.toLowerCase().includes(q),
    );
    const focusedModel =
      discovered.find((m) => m.path === state.hoveredModel) ??
      discovered.find((m) => m.path === state.selectedModelPath) ??
      discovered[0] ??
      null;
    const totalRamBytes =
      state.telemetry?.engine?.capabilities?.total_ram_bytes ||
      (state.telemetry?.memory_total_mib ? state.telemetry.memory_total_mib * 1024 * 1024 : 0);
    const memDenom = focusedModel
      ? Math.max(
          totalRamBytes,
          focusedModel.file_size_bytes +
            focusedModel.kv_bytes_estimate +
            focusedModel.recurrent_bytes_estimate +
            focusedModel.reserve_bytes,
          1,
        )
      : 1;
    const segPct = (v: number) => (focusedModel ? Math.max(0, Math.min(100, (v / memDenom) * 100)).toFixed(1) : "0");
    return `<div class="modal-backdrop" id="modal-close"><div class="modal model-library-modal" role="dialog" aria-modal="true" aria-label="Model library">
      <h2>Model library</h2>
      <div class="field">
        <label for="models-dir-input">Models folder</label>
        <div class="model-dir-bar">
          <input id="models-dir-input" class="input" placeholder="/absolute/path/to/gguf-models" value="${esc(state.modelsDirInput)}" style="flex:1;font-family:var(--font-mono);" />
          <button type="button" class="btn btn-primary" id="btn-scan-models-dir" ${state.modelsDirLoading ? "disabled" : ""}>${state.modelsDirLoading ? "Scanning..." : "Scan folder"}</button>
        </div>
      </div>
      <div class="field"><label class="sr-only" for="modal-query">Filter discovered models</label><input id="modal-query" placeholder="Filter models by name or family..." value="${esc(state.modalQuery)}" /></div>
      <div class="model-library-grid">
        <div class="model-list-col">
          ${
            state.modelsDirLoading
              ? `<div class="state-msg">Scanning folder for GGUF models...</div>`
              : state.modelsDirError
              ? `<div class="state-msg err">Scan failed: ${esc(state.modelsDirError)}. Check the folder path and try again.</div>`
              : discovered.length === 0
              ? `<div class="state-msg">${
                  !state.modelsDir
                    ? "No models folder set. Enter a local folder path above and click Scan folder."
                    : q
                    ? `No models match "${esc(state.modalQuery)}".`
                    : `No GGUF models found in ${esc(state.modelsDir)}.`
                }</div>`
              : discovered
                  .map(
                    (m) => `<button type="button" class="model-row ${focusedModel?.path === m.path ? "active" : ""}" data-select-gguf="${esc(m.path)}">
                      <div class="model-row-top">
                        <span class="model-row-name">${esc(m.name)}</span>
                        <span class="residency-tag ${residencyClass(m.residency_policy)}">${esc(residencyLabel(m.residency_policy))}</span>
                      </div>
                      <div class="model-row-meta">
                        <span>${esc(m.family || m.architecture || "unknown")}</span>
                        <span>${esc(m.quant_summary || "unknown")}</span>
                        <span>${fmtBytes(m.file_size_bytes)}</span>
                      </div>
                    </button>`,
                  )
                  .join("")
          }
        </div>
        <div class="model-meta-card">
          ${
            focusedModel
              ? `<div style="font-weight:600;font-size:12px;word-break:break-word;">${esc(focusedModel.name)}</div>
                <div class="model-meta-row"><span>Family</span><span>${esc(focusedModel.family || focusedModel.architecture)}</span></div>
                <div class="model-meta-row"><span>Quant</span><span>${esc(focusedModel.quant_summary || "--")}</span></div>
                <div class="model-meta-row"><span>Context</span><span>${fmtNum(focusedModel.context_length)}</span></div>
                <div class="model-meta-row"><span>Layers</span><span>${focusedModel.layer_count}</span></div>
                ${focusedModel.expert_count > 0 ? `<div class="model-meta-row"><span>Experts</span><span>${focusedModel.expert_used_count}/${focusedModel.expert_count}</span></div>` : ""}
                ${focusedModel.ssm_state_size > 0 ? `<div class="model-meta-row"><span>SSM state</span><span>${fmtNum(focusedModel.ssm_state_size)}</span></div>` : ""}
                <div class="model-meta-row"><span>Residency</span><span>${esc(residencyLabel(focusedModel.residency_policy))}</span></div>
                <div class="mem-plan">
                  <div class="model-meta-row"><span>Memory plan</span><span>${totalRamBytes ? `vs ${fmtBytes(totalRamBytes)}` : "estimated"}</span></div>
                  <div class="mem-plan-bar" aria-label="Memory plan breakdown">
                    <span class="mem-seg-weights" style="width:${segPct(focusedModel.file_size_bytes)}%;" title="Weights ${fmtBytes(focusedModel.file_size_bytes)}"></span>
                    <span class="mem-seg-kv" style="width:${segPct(focusedModel.kv_bytes_estimate)}%;" title="KV Cache ${fmtBytes(focusedModel.kv_bytes_estimate)}"></span>
                    ${focusedModel.recurrent_bytes_estimate > 0 ? `<span class="mem-seg-rec" style="width:${segPct(focusedModel.recurrent_bytes_estimate)}%;" title="Recurrent ${fmtBytes(focusedModel.recurrent_bytes_estimate)}"></span>` : ""}
                    <span class="mem-seg-reserve" style="width:${segPct(focusedModel.reserve_bytes)}%;" title="OS Reserve ${fmtBytes(focusedModel.reserve_bytes)}"></span>
                  </div>
                  <div class="mem-legend">
                    <span class="mem-legend-item"><span class="mem-swatch mem-seg-weights" aria-hidden="true"></span>Weights ${fmtBytes(focusedModel.file_size_bytes)}</span>
                    <span class="mem-legend-item"><span class="mem-swatch mem-seg-kv" aria-hidden="true"></span>KV ${fmtBytes(focusedModel.kv_bytes_estimate)}</span>
                    <span class="mem-legend-item"><span class="mem-swatch mem-seg-rec" aria-hidden="true"></span>Rec ${fmtBytes(focusedModel.recurrent_bytes_estimate)}</span>
                    <span class="mem-legend-item"><span class="mem-swatch mem-seg-reserve" aria-hidden="true"></span>Reserve ${fmtBytes(focusedModel.reserve_bytes)}</span>
                  </div>
                </div>
                <button type="button" class="btn btn-primary" id="btn-activate-gguf" data-path="${esc(focusedModel.path)}" style="margin-top:auto;">Activate in harness</button>`
              : `<div class="state-msg">Select a scanned GGUF model to inspect its architecture and memory plan.</div>`
          }
        </div>
      </div>
      <div class="modal-actions" style="justify-content:space-between;">
        <button type="button" class="btn" id="btn-manage-models">Engine settings</button>
        <button type="button" class="btn" id="btn-modal-cancel">Close</button>
      </div>
    </div></div>`;
  }

  if (state.modal === "files") {
    const list = state.files.filter((f) => !state.modalQuery || f.toLowerCase().includes(state.modalQuery.toLowerCase())).slice(0, 80);
    return `<div class="modal-backdrop" id="modal-close"><div class="modal" role="dialog" aria-modal="true" aria-label="Attach file">
      <h2>Attach project file</h2>
      <div class="field"><label class="sr-only" for="modal-query">Filter project files</label><input id="modal-query" placeholder="Filter project files..." value="${esc(state.modalQuery)}" /></div>
      <div class="palette-list">
        ${
          state.filesLoading
            ? `<div class="state-msg">Loading project files...</div>`
            : state.filesError
            ? `<div class="state-msg err">Could not load files: ${esc(state.filesError)}. Verify ditchd is running.</div>`
            : list.length === 0
            ? `<div class="state-msg">${state.modalQuery ? `No files match "${esc(state.modalQuery)}".` : "No files found in workspace root."}</div>`
            : list.map((f) => `<button type="button" class="palette-item" data-file="${esc(f)}"><span style="font-family:var(--font-mono);font-size:12px;">${esc(f)}</span></button>`).join("")
        }
      </div>
      <div class="modal-actions"><button type="button" class="btn" id="btn-modal-cancel">Close</button></div>
    </div></div>`;
  }

  return `<div class="modal-backdrop" id="modal-close"><div class="modal" role="dialog" aria-modal="true" aria-label="Projects">
    <h2>Projects & Workspaces</h2>
    <div class="palette-list">
      ${state.projects.length === 0 ? `<div class="state-msg">No saved projects yet. Add an absolute folder path below.</div>` : ""}
      ${state.projects
        .map(
          (pr) => `<button type="button" class="palette-item" data-select-proj="${esc(pr.path)}">
            <div><div style="font-weight:500;">${esc(pr.name)}</div><div style="font-family:var(--font-mono);font-size:11px;color:var(--text-muted);">${esc(pr.path)}</div></div>
            <span style="font-family:var(--font-mono);font-size:11px;color:var(--text-muted);">${esc(pr.is_git ? pr.branch || "git" : "No Git")}</span>
          </button>`,
        )
        .join("")}
    </div>
    <div class="field">
      <label for="new-proj-path">Add project folder path</label>
      <div style="display:flex;gap:8px;">
        <input id="new-proj-path" class="input" placeholder="/absolute/path/to/project" value="${esc(state.newProjectPath)}" />
        <button type="button" class="btn btn-primary" id="btn-add-project">Add</button>
      </div>
    </div>
    <div class="modal-actions"><button type="button" class="btn" id="btn-modal-cancel">Close</button></div>
  </div></div>`;
}

function render() {
  applyTheme();
  const pendingApproval = state.approvals[0];
  const mobileDrawerOpen = state.sidebarOpen || state.inspectorOpen;

  app.innerHTML = `
    <div class="app-frame">
      ${renderTopBar()}
      <div class="workspace-body">
        ${mobileDrawerOpen ? `<button type="button" class="overlay-scrim" id="overlay-scrim" aria-label="Close open panel"></button>` : ""}
        ${renderSidebar()}
        <div class="center-col">
          <div class="split-panes">
            <main class="main-pane">
              ${state.active ? renderActiveTranscript() : renderHomeCanvas()}
            </main>
            ${renderInspector()}
          </div>
          ${renderTerminalDrawer()}
        </div>
      </div>
    </div>
    ${state.toast ? `<div role="status" aria-live="polite" style="position:fixed;bottom:16px;right:16px;background:var(--bg-elevated);border:1px solid var(--border-strong);color:var(--text-primary);padding:8px 14px;border-radius:var(--radius-md);font-size:12.5px;z-index:80;">${esc(state.toast)}</div>` : ""}
    ${pendingApproval ? renderApprovalModal(pendingApproval) : ""}
    ${state.modal !== "none" ? renderModal() : ""}
  `;

  bindEvents();
  const composerEl = document.getElementById("composer") as HTMLTextAreaElement | null;
  if (composerEl) {
    composerEl.style.height = "auto";
    composerEl.style.height = `${Math.min(200, composerEl.scrollHeight)}px`;
  }
  if (state.focusModelsDirInput) {
    state.focusModelsDirInput = false;
    (document.getElementById("models-dir-input") as HTMLInputElement | null)?.focus();
  }
  const tr = document.getElementById("transcript");
  if (tr && state.busy) tr.scrollTop = tr.scrollHeight;
  const termOut = document.getElementById("terminal-out");
  if (termOut) termOut.scrollTop = termOut.scrollHeight;
}

function bindEvents() {
  document.getElementById("overlay-scrim")?.addEventListener("click", () => {
    state.sidebarOpen = false;
    state.inspectorOpen = false;
    render();
  });
  document.getElementById("btn-toggle-sidebar")?.addEventListener("click", () => {
    state.sidebarOpen = !state.sidebarOpen;
    if (window.innerWidth <= 900 && state.sidebarOpen) state.inspectorOpen = false;
    render();
  });
  document.getElementById("btn-new-tab")?.addEventListener("click", () => {
    state.activeId = null;
    state.active = null;
    state.contextTel = null;
    state.error = "";
    render();
  });
  document.getElementById("btn-new-session")?.addEventListener("click", () => void newSession());
  document.getElementById("btn-toggle-terminal")?.addEventListener("click", () => {
    state.terminalOpen = !state.terminalOpen;
    render();
  });
  document.getElementById("btn-close-terminal")?.addEventListener("click", () => {
    state.terminalOpen = false;
    render();
  });
  document.getElementById("btn-toggle-inspector")?.addEventListener("click", async () => {
    state.inspectorOpen = !state.inspectorOpen;
    if (window.innerWidth <= 900 && state.inspectorOpen) state.sidebarOpen = false;
    if (state.inspectorOpen) await refreshWorkspaceData();
    render();
  });
  document.getElementById("btn-server-status")?.addEventListener("click", async () => {
    state.serverPopOpen = !state.serverPopOpen;
    if (state.serverPopOpen) {
      state.workspaceLoading = true;
      state.workspaceError = "";
      render();
      try {
        state.workspace = await api.workspaceStatus();
      } catch (err) {
        state.workspaceError = String(err);
      } finally {
        state.workspaceLoading = false;
      }
    }
    render();
  });
  document.querySelectorAll<HTMLButtonElement>("[data-srv-tab]").forEach((el) => {
    el.addEventListener("click", () => {
      state.serverPopTab = el.dataset.srvTab as ServerPopTab;
      render();
    });
  });
  document.getElementById("btn-reload-ws")?.addEventListener("click", async () => {
    state.workspace = await api.workspaceReload().catch(() => null);
    showToast("Workspace config & skills reloaded");
  });
  document.getElementById("btn-open-palette")?.addEventListener("click", () => {
    state.modal = "palette";
    state.modalQuery = "";
    render();
  });
  document.getElementById("btn-open-settings")?.addEventListener("click", async () => {
    await openSettings("general");
  });
  document.getElementById("btn-open-models")?.addEventListener("click", async () => {
    await Promise.all([loadModels(), loadModelsDir()]);
    state.modal = "models";
    state.modalQuery = "";
    render();
  });
  document.getElementById("btn-home-choose-models-dir")?.addEventListener("click", async () => {
    await loadModelsDir();
    state.modal = "models";
    state.modalQuery = "";
    state.focusModelsDirInput = true;
    render();
  });
  document.getElementById("btn-engine-status")?.addEventListener("click", async () => {
    await openSettings("servers");
  });
  document.querySelectorAll<HTMLButtonElement>("[data-copy-code]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const code = btn.closest(".code-block-wrap")?.querySelector("code")?.textContent ?? "";
      copyText(btn, code);
    });
  });
  document.querySelectorAll<HTMLButtonElement>("[data-copy-msg]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const msg = state.active?.messages.find((m) => m.id === btn.dataset.copyMsg);
      const text = msg?.parts.filter((p) => p.kind === "text").map((p) => p.text).join("\n\n") || msg?.content || "";
      copyText(btn, text);
    });
  });
  document.getElementById("btn-open-projects")?.addEventListener("click", async () => {
    const res = await api.projects().catch(() => null);
    if (res) state.projects = res.projects;
    state.modal = "projects";
    render();
  });
  document.getElementById("btn-git-branch")?.addEventListener("click", async () => {
    if (!state.git.is_repo) {
      await api.gitInit();
      state.git = await api.gitStatus().catch(() => state.git);
      showToast("Initialized Git repository");
    } else {
      state.inspectorOpen = true;
      state.inspectorTab = "files";
      await refreshWorkspaceData();
    }
    render();
  });
  document.getElementById("btn-review-changes")?.addEventListener("click", async () => {
    state.inspectorOpen = true;
    state.inspectorTab = "files";
    await refreshWorkspaceData();
    render();
  });
  document.getElementById("btn-open-context")?.addEventListener("click", async () => {
    state.inspectorOpen = true;
    state.inspectorTab = "context";
    if (state.active) state.contextTel = await api.sessionContext(state.active.id).catch(() => null);
    render();
  });
  document.getElementById("btn-compact-now")?.addEventListener("click", () => void runSlash("/compact"));
  document.getElementById("btn-refresh-inspector")?.addEventListener("click", async () => {
    await refreshWorkspaceData();
    render();
  });
  document.getElementById("btn-git-init-inline")?.addEventListener("click", async () => {
    await api.gitInit();
    state.git = await api.gitStatus().catch(() => state.git);
    showToast("Git repository initialized");
    render();
  });
  document.getElementById("btn-attach-file")?.addEventListener("click", async () => {
    state.modal = "files";
    state.modalQuery = "";
    state.filesLoading = true;
    state.filesError = "";
    render();
    try {
      state.files = await api.files();
    } catch (err) {
      state.filesError = String(err);
    } finally {
      state.filesLoading = false;
    }
    render();
  });
  document.getElementById("btn-mode-toggle")?.addEventListener("click", () => void toggleMode());
  document.getElementById("effort-select")?.addEventListener("change", async (e) => {
    state.effort = (e.target as HTMLSelectElement).value as EffortLevel;
    if (state.active) await api.updateSession(state.active.id, { reasoning_effort: state.effort });
  });
  document.getElementById("session-search")?.addEventListener("input", (e) => {
    state.search = (e.target as HTMLInputElement).value;
    render();
    const el = document.getElementById("session-search") as HTMLInputElement | null;
    el?.focus();
    el?.setSelectionRange(el.value.length, el.value.length);
  });

  // Tabs & Sessions
  document.querySelectorAll<HTMLButtonElement>("[data-sid]").forEach((el) => {
    el.addEventListener("click", () => void selectSession(el.dataset.sid!));
  });
  document.querySelectorAll<HTMLButtonElement>("[data-tab-sid]").forEach((el) => {
    el.addEventListener("click", () => void selectSession(el.dataset.tabSid!));
  });
  document.querySelectorAll<HTMLButtonElement>("[data-close-tab]").forEach((el) => {
    el.addEventListener("click", (e) => {
      e.stopPropagation();
      const id = el.dataset.closeTab!;
      state.openTabIds = state.openTabIds.filter((x) => x !== id);
      persistTabs();
      if (state.activeId === id) {
        const nextId = state.openTabIds[state.openTabIds.length - 1] ?? null;
        if (nextId) void selectSession(nextId);
        else {
          state.activeId = null;
          state.active = null;
          state.contextTel = null;
        }
      }
      render();
    });
  });

  // Attachments
  document.querySelectorAll<HTMLButtonElement>("[data-rm-file]").forEach((el) => {
    el.addEventListener("click", () => {
      state.attachments = state.attachments.filter((f) => f !== el.dataset.rmFile);
      render();
    });
  });

  function applyMention(path: string) {
    const m = activeMentionQuery();
    if (m) {
      state.input = state.input.slice(0, m.start) + state.input.slice(m.start + m.query.length + 1);
    }
    if (!state.attachments.includes(path)) state.attachments.push(path);
    state.mentionIdx = 0;
    state.mentionDismissed = false;
    render();
    const c2 = document.getElementById("composer") as HTMLTextAreaElement | null;
    c2?.focus();
    c2?.setSelectionRange(c2.value.length, c2.value.length);
  }

  const composer = document.getElementById("composer") as HTMLTextAreaElement | null;
  composer?.addEventListener("input", () => {
    const prevSlash = activeSlashMatches().length;
    const prevMention = Boolean(activeMentionQuery());
    state.input = composer.value;
    composer.style.height = "auto";
    composer.style.height = `${Math.min(200, composer.scrollHeight)}px`;
    const tokEl = document.getElementById("composer-tok-count");
    if (tokEl) tokEl.textContent = state.input.length ? `~${approxTokens(state.input)} tok` : "";
    state.mentionDismissed = false;
    const nextSlash = activeSlashMatches().length;
    const nextMentionQ = activeMentionQuery();
    if (nextMentionQ && state.files.length === 0 && !state.filesLoading) {
      state.filesLoading = true;
      state.filesError = "";
      void api.files()
        .then((files) => { state.files = files; })
        .catch((err) => { state.filesError = String(err); })
        .finally(() => {
          state.filesLoading = false;
          if (activeMentionQuery()) {
            render();
            const c2 = document.getElementById("composer") as HTMLTextAreaElement | null;
            c2?.focus();
            c2?.setSelectionRange(c2.value.length, c2.value.length);
          }
        });
    }
    if (prevSlash !== nextSlash || nextSlash > 0 || prevMention !== Boolean(nextMentionQ) || Boolean(nextMentionQ)) {
      state.slashIdx = 0;
      state.mentionIdx = 0;
      render();
      const c2 = document.getElementById("composer") as HTMLTextAreaElement | null;
      c2?.focus();
      c2?.setSelectionRange(c2.value.length, c2.value.length);
    }
  });
  composer?.addEventListener("keydown", async (e) => {
    const slash = activeSlashMatches();
    if (slash.length > 0) {
      if (e.key === "ArrowDown") {
        e.preventDefault();
        state.slashIdx = (state.slashIdx + 1) % slash.length;
        render();
        (document.getElementById("composer") as HTMLTextAreaElement | null)?.focus();
        return;
      }
      if (e.key === "ArrowUp") {
        e.preventDefault();
        state.slashIdx = (state.slashIdx - 1 + slash.length) % slash.length;
        render();
        (document.getElementById("composer") as HTMLTextAreaElement | null)?.focus();
        return;
      }
      if (e.key === "Enter" && !e.shiftKey) {
        e.preventDefault();
        const picked = slash[state.slashIdx]?.cmd ?? state.input.trim();
        state.input = "";
        await runSlash(picked);
        return;
      }
    }
    const mentions = slash.length === 0 ? activeMentionMatches() : [];
    if (mentions.length > 0) {
      if (e.key === "ArrowDown") {
        e.preventDefault();
        state.mentionIdx = (state.mentionIdx + 1) % mentions.length;
        render();
        (document.getElementById("composer") as HTMLTextAreaElement | null)?.focus();
        return;
      }
      if (e.key === "ArrowUp") {
        e.preventDefault();
        state.mentionIdx = (state.mentionIdx - 1 + mentions.length) % mentions.length;
        render();
        (document.getElementById("composer") as HTMLTextAreaElement | null)?.focus();
        return;
      }
      if (e.key === "Enter" && !e.shiftKey) {
        e.preventDefault();
        applyMention(mentions[state.mentionIdx] ?? mentions[0]);
        return;
      }
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        state.mentionDismissed = true;
        render();
        (document.getElementById("composer") as HTMLTextAreaElement | null)?.focus();
        return;
      }
    }
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      await sendPrompt();
    } else if (e.key === "Tab" && !state.input) {
      e.preventDefault();
      await toggleMode();
    }
  });
  document.querySelectorAll<HTMLButtonElement>("[data-slash]").forEach((el) => {
    el.addEventListener("click", async () => {
      state.input = "";
      await runSlash(el.dataset.slash!);
    });
  });
  document.querySelectorAll<HTMLButtonElement>("[data-mention]").forEach((el) => {
    el.addEventListener("click", () => applyMention(el.dataset.mention!));
  });
  document.getElementById("btn-send")?.addEventListener("click", () => void sendPrompt());
  document.getElementById("btn-stop")?.addEventListener("click", async () => {
    if (state.active) await api.abort(state.active.id);
    state.busy = false;
    render();
  });

  // Inspector
  document.querySelectorAll<HTMLButtonElement>("[data-insp-tab]").forEach((el) => {
    el.addEventListener("click", async () => {
      state.inspectorTab = el.dataset.inspTab as InspectorTab;
      if (state.inspectorTab === "context" && state.active) {
        state.contextTel = await api.sessionContext(state.active.id).catch(() => null);
      }
      render();
    });
  });
  document.getElementById("inspector-file-filter")?.addEventListener("input", (e) => {
    state.fileFilter = (e.target as HTMLInputElement).value;
    render();
    const f = document.getElementById("inspector-file-filter") as HTMLInputElement | null;
    f?.focus();
    f?.setSelectionRange(f.value.length, f.value.length);
  });
  document.querySelectorAll<HTMLButtonElement>("[data-diff-path]").forEach((el) => {
    el.addEventListener("click", async () => {
      const path = el.dataset.diffPath!;
      const res = await api.gitDiff(path).catch(() => ({ diff: "Unable to load diff" }));
      state.selectedFile = path;
      state.selectedFileContent = res.diff;
      state.selectedFileIsDiff = true;
      render();
    });
  });
  document.querySelectorAll<HTMLButtonElement>("[data-open-file]").forEach((el) => {
    el.addEventListener("click", async () => {
      const path = el.dataset.openFile!;
      const res = await api.fileContent(path).catch((e) => ({ content: String(e) }));
      state.selectedFile = path;
      state.selectedFileContent = res.content;
      state.selectedFileIsDiff = false;
      render();
    });
  });
  document.getElementById("btn-close-file-preview")?.addEventListener("click", () => {
    state.selectedFile = null;
    render();
  });

  // Terminal
  document.querySelectorAll<HTMLButtonElement>("[data-term-tab]").forEach((el) => {
    el.addEventListener("click", () => {
      state.activeTermId = el.dataset.termTab!;
      render();
    });
  });
  document.getElementById("btn-add-term-tab")?.addEventListener("click", () => {
    const idx = state.termTabs.length + 1;
    const id = `t${Date.now()}`;
    state.termTabs.push({ id, title: `Terminal ${idx}`, entries: [], input: "", busy: false });
    state.activeTermId = id;
    render();
  });
  const termInput = document.getElementById("terminal-input") as HTMLInputElement | null;
  termInput?.addEventListener("input", () => {
    const tab = state.termTabs.find((t) => t.id === state.activeTermId);
    if (tab) tab.input = termInput.value;
  });
  termInput?.addEventListener("keydown", async (e) => {
    if (e.key !== "Enter") return;
    const tab = state.termTabs.find((t) => t.id === state.activeTermId);
    if (!tab || !tab.input.trim() || tab.busy) return;
    const cmd = tab.input.trim();
    tab.input = "";
    tab.busy = true;
    render();
    try {
      const res = await api.terminalExec(cmd, state.prefs.terminalShell);
      tab.entries.push({ cmd, output: res.output, exitCode: res.exit_code, durationMs: res.duration_ms });
    } catch (err) {
      tab.entries.push({ cmd, output: String(err), exitCode: 1, durationMs: 0 });
    }
    tab.busy = false;
    render();
    (document.getElementById("terminal-input") as HTMLInputElement | null)?.focus();
  });

  // Approvals
  const approval = state.approvals[0];
  if (approval) {
    document.getElementById("btn-allow-approval")?.addEventListener("click", async () => {
      await api.decideApproval(approval.id, true, approval.args_sha256);
      state.approvals = state.approvals.filter((a) => a.id !== approval.id);
      render();
    });
    document.getElementById("btn-deny-approval")?.addEventListener("click", async () => {
      await api.decideApproval(approval.id, false, approval.args_sha256);
      state.approvals = state.approvals.filter((a) => a.id !== approval.id);
      render();
    });
  }

  // Modal controls
  document.getElementById("btn-modal-cancel")?.addEventListener("click", () => {
    state.modal = "none";
    render();
  });
  document.getElementById("modal-close")?.addEventListener("click", (e) => {
    if (e.target === e.currentTarget) {
      state.modal = "none";
      render();
    }
  });
  document.getElementById("modal-query")?.addEventListener("input", (e) => {
    state.modalQuery = (e.target as HTMLInputElement).value;
    render();
    const q = document.getElementById("modal-query") as HTMLInputElement | null;
    q?.focus();
    q?.setSelectionRange(q.value.length, q.value.length);
  });

  document.querySelectorAll<HTMLButtonElement>("[data-cmd]").forEach((el) => {
    el.addEventListener("click", async () => {
      const cmd = el.dataset.cmd!;
      state.modal = "none";
      if (cmd === "new") await newSession();
      if (cmd === "home") { state.activeId = null; state.active = null; state.contextTel = null; }
      if (cmd === "terminal") state.terminalOpen = !state.terminalOpen;
      if (cmd === "compact") await runSlash("/compact");
      if (cmd === "init") await runSlash("/init");
      if (cmd === "mode") await toggleMode();
      if (cmd === "models") { await loadModels(); state.modal = "models"; state.modalQuery = ""; }
      if (cmd === "files") { state.files = await api.files().catch(() => []); state.modal = "files"; state.modalQuery = ""; }
      if (cmd === "projects") { const r = await api.projects().catch(() => null); if (r) state.projects = r.projects; state.modal = "projects"; }
      if (cmd === "theme") { state.prefs.theme = state.prefs.theme === "dark" ? "light" : "dark"; savePrefs(state.prefs); }
      if (cmd === "settings") await openSettings("general");
      if (cmd === "delete" && state.active) {
        const delId = state.active.id;
        await api.deleteSession(delId);
        state.openTabIds = state.openTabIds.filter((x) => x !== delId);
        persistTabs();
        state.sessions = await api.sessions();
        state.activeId = null;
        state.active = null;
        state.contextTel = null;
      }
      render();
    });
  });

  document.querySelectorAll<HTMLButtonElement>("[data-model]").forEach((el) => {
    el.addEventListener("click", () => void selectModel(el.dataset.model!));
    el.addEventListener("mouseenter", () => { state.hoveredModel = el.dataset.hoverModel ?? el.dataset.model!; });
  });
  document.getElementById("models-dir-input")?.addEventListener("input", (e) => {
    state.modelsDirInput = (e.target as HTMLInputElement).value;
  });
  document.getElementById("models-dir-input")?.addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      e.preventDefault();
      void scanModelsDir(state.modelsDirInput);
    }
  });
  document.getElementById("btn-scan-models-dir")?.addEventListener("click", () => {
    void scanModelsDir(state.modelsDirInput);
  });
  document.querySelectorAll<HTMLButtonElement>("[data-select-gguf]").forEach((el) => {
    el.addEventListener("click", () => {
      state.hoveredModel = el.dataset.selectGguf ?? null;
      render();
    });
  });
  document.getElementById("btn-activate-gguf")?.addEventListener("click", (e) => {
    const path = (e.currentTarget as HTMLButtonElement).dataset.path;
    if (path) void activateModelFile(path);
  });
  document.getElementById("btn-save-model")?.addEventListener("click", async () => {
    if (state.modalQuery.trim()) await selectModel(state.modalQuery.trim());
  });
  document.getElementById("btn-manage-models")?.addEventListener("click", () => void openSettings("servers"));
  document.querySelectorAll<HTMLButtonElement>("[data-file]").forEach((el) => {
    el.addEventListener("click", () => {
      const f = el.dataset.file!;
      if (!state.attachments.includes(f)) state.attachments.push(f);
      state.modal = "none";
      render();
    });
  });

  // Projects
  document.querySelectorAll<HTMLButtonElement>("[data-select-proj]").forEach((el) => {
    el.addEventListener("click", async () => {
      const res = await api.selectProject(el.dataset.selectProj!);
      state.projectRoot = res.project_root;
      state.git = res.git;
      state.modal = "none";
      await refreshWorkspaceData();
      showToast(`Switched project to ${projectBaseName(res.project_root)}`);
    });
  });
  document.getElementById("new-proj-path")?.addEventListener("input", (e) => {
    state.newProjectPath = (e.target as HTMLInputElement).value;
  });
  document.getElementById("btn-add-project")?.addEventListener("click", async () => {
    if (!state.newProjectPath.trim()) return;
    try {
      await api.addProject(state.newProjectPath.trim());
      const res = await api.projects();
      state.projects = res.projects;
      state.newProjectPath = "";
      render();
    } catch (err) {
      showToast(`Could not add project: ${err}`);
    }
  });

  // Settings events
  document.querySelectorAll<HTMLButtonElement>("[data-set-tab]").forEach((el) => {
    el.addEventListener("click", async () => {
      state.settingsTab = el.dataset.setTab as SettingsTab;
      if (state.settingsTab === "providers") state.providers = await api.providers().catch(() => []);
      if (state.settingsTab === "models") await loadModels();
      render();
    });
  });
  document.querySelectorAll<HTMLButtonElement>("[data-switch]").forEach((el) => {
    el.addEventListener("click", async () => {
      const key = el.dataset.switch as keyof DesktopPrefs;
      (state.prefs as unknown as Record<string, unknown>)[key] = !state.prefs[key];
      savePrefs(state.prefs);
      if (key === "autoAccept") {
        await api.updateConfig({ auto_accept_permissions: state.prefs.autoAccept }).catch(() => null);
      }
      render();
    });
  });
  document.getElementById("pref-shell")?.addEventListener("change", (e) => {
    state.prefs.terminalShell = (e.target as HTMLSelectElement).value;
    savePrefs(state.prefs);
  });
  document.getElementById("btn-theme-toggle")?.addEventListener("click", () => {
    state.prefs.theme = state.prefs.theme === "dark" ? "light" : "dark";
    savePrefs(state.prefs);
    render();
  });
  document.getElementById("btn-zoom-in")?.addEventListener("click", () => { state.zoom = Math.min(1.4, +(state.zoom + 0.1).toFixed(1)); render(); });
  document.getElementById("btn-zoom-out")?.addEventListener("click", () => { state.zoom = Math.max(0.8, +(state.zoom - 0.1).toFixed(1)); render(); });
  document.getElementById("btn-zoom-reset")?.addEventListener("click", () => { state.zoom = 1; render(); });
  document.getElementById("btn-pair-start")?.addEventListener("click", async () => {
    state.pairInfo = await api.pairStart();
    render();
  });
  document.querySelectorAll<HTMLButtonElement>("[data-revoke]").forEach((el) => {
    el.addEventListener("click", async () => {
      await api.revokeDevice(el.dataset.revoke!);
      state.devices = await api.devices();
      render();
    });
  });
  document.getElementById("cfg-models-dir")?.addEventListener("input", (e) => {
    state.modelsDirInput = (e.target as HTMLInputElement).value;
  });
  document.getElementById("btn-cfg-scan-models")?.addEventListener("click", () => {
    void scanModelsDir(state.modelsDirInput);
  });
  document.getElementById("btn-reset-engine-defaults")?.addEventListener("click", async () => {
    state.settingsError = "";
    try {
      state.config = await api.updateConfig({
        dory_loops: 1,
        memory_reserve_mb: 512,
        kv_quant: "f32",
        power_mode: "balanced",
        engine_backend: "auto",
        ssd_offload: false,
      });
      showToast("Engine defaults restored");
    } catch (err) {
      state.settingsError = `Failed to reset defaults: ${err}`;
    }
    render();
  });
  document.getElementById("btn-save-settings")?.addEventListener("click", async () => {
    state.settingsError = "";
    const model = (document.getElementById("cfg-model") as HTMLInputElement).value.trim();
    const rawCtx = Number((document.getElementById("cfg-context-limit") as HTMLInputElement).value);
    if (!Number.isFinite(rawCtx) || rawCtx < 256) {
      state.settingsError = "Context limit must be at least 256 tokens.";
      render();
      return;
    }
    const rawLoops = Number((document.getElementById("cfg-dory-loops") as HTMLInputElement).value);
    if (!Number.isFinite(rawLoops) || rawLoops < 1 || rawLoops > 4) {
      state.settingsError = "Dory loop count must be between 1 and 4.";
      render();
      return;
    }
    const rawReserve = (document.getElementById("cfg-memory-reserve") as HTMLInputElement).value;
    const memory_reserve_mb = rawReserve === "" ? 512 : Number(rawReserve);
    if (!Number.isFinite(memory_reserve_mb) || memory_reserve_mb < 0) {
      state.settingsError = "Memory reserve must be 0 MB or higher.";
      render();
      return;
    }
    const engine_backend = (document.getElementById("cfg-engine-backend") as HTMLSelectElement).value as
      | "auto"
      | "cpu"
      | "vulkan"
      | "mlx"
      | "npu";
    const power_mode = (document.getElementById("cfg-power-mode") as HTMLSelectElement).value as
      | "performance"
      | "balanced"
      | "battery"
      | "quiet";
    const kv_quant = (document.getElementById("cfg-kv-quant") as HTMLSelectElement).value as KvQuant;
    const dory_loops = Math.round(rawLoops);
    const ssd_offload = (document.getElementById("cfg-ssd-offload") as HTMLInputElement).checked;
    const modelsDirRaw = (document.getElementById("cfg-models-dir") as HTMLInputElement | null)?.value.trim() ?? "";
    const body: Parameters<typeof api.updateConfig>[0] = {
      context_limit: Math.round(rawCtx),
      engine_backend,
      power_mode,
      kv_quant,
      dory_loops,
      memory_reserve_mb: Math.round(memory_reserve_mb),
      ssd_offload,
      models_dir: modelsDirRaw || null,
    };
    if (model) { body.model = model; state.model = model; }
    try {
      state.config = await api.updateConfig(body);
      state.modelsDir = state.config.models_dir ?? (modelsDirRaw || null);
      showToast("Engine settings saved");
    } catch (err) {
      state.settingsError = `Failed to save engine settings: ${err}`;
    }
    render();
  });
}

async function openSettings(tab: SettingsTab) {
  state.settingsError = "";
  state.config = await api.config().catch(() => null);
  state.devices = await api.devices().catch(() => []);
  state.providers = await api.providers().catch(() => []);
  if (state.config?.models_dir && !state.modelsDirInput) {
    state.modelsDirInput = state.config.models_dir;
    state.modelsDir = state.config.models_dir;
  }
  state.settingsTab = tab;
  state.modal = "settings";
  render();
}

async function loadModelsDir() {
  state.modelsDirLoading = true;
  state.modelsDirError = "";
  try {
    const res = await api.modelsDir();
    state.modelsDir = res.models_dir ?? null;
    if (res.models_dir) state.modelsDirInput = res.models_dir;
    state.selectedModelPath = res.selected_model_path ?? null;
    state.discoveredModels = res.models ?? [];
    if (res.error) state.modelsDirError = res.error;
  } catch (err) {
    state.modelsDirError = String(err);
  } finally {
    state.modelsDirLoading = false;
  }
}

async function scanModelsDir(path: string) {
  const trimmed = path.trim();
  if (!trimmed) {
    state.modelsDirError = "Enter an absolute folder path to scan.";
    render();
    return;
  }
  state.modelsDirLoading = true;
  state.modelsDirError = "";
  render();
  try {
    const res = await api.setModelsDir(trimmed);
    state.modelsDir = res.models_dir;
    state.modelsDirInput = res.models_dir;
    state.discoveredModels = res.models ?? [];
    if (res.error) state.modelsDirError = res.error;
    else showToast(`Scanned ${state.discoveredModels.length} GGUF model${state.discoveredModels.length === 1 ? "" : "s"}`);
  } catch (err) {
    state.modelsDirError = String(err);
  } finally {
    state.modelsDirLoading = false;
  }
  render();
}

async function activateModelFile(path: string) {
  try {
    const res = await api.selectModelFile(path);
    state.selectedModelPath = res.selected_model_path;
    state.model = res.active_model;
    if (state.active) await api.updateSession(state.active.id, { model: res.active_model }).catch(() => null);
    state.modal = "none";
    showToast(`Activated ${res.model_info?.name || res.active_model}`);
  } catch (err) {
    state.modelsDirError = `Could not activate model: ${err}`;
  }
  render();
}

async function loadModels() {
  state.modelsLoading = true;
  state.modelsError = "";
  try {
    const m = await api.models();
    state.models = m.models.map((x) => {
      if ("path" in x) {
        return { id: x.name, provider: x.family || x.architecture || "local gguf", ownedBy: "local" };
      }
      return { id: x.id, provider: x.owned_by || "active endpoint", ownedBy: x.owned_by };
    });
    if (m.models_dir) {
      state.modelsDir = m.models_dir;
      state.modelsDirInput = m.models_dir;
    }
    if (m.selected_model_path) state.selectedModelPath = m.selected_model_path;
    if (m.error) state.modelsError = m.error;
  } catch (err) {
    state.modelsError = String(err);
  } finally {
    state.modelsLoading = false;
  }
}

async function refreshWorkspaceData() {
  state.filesLoading = true;
  state.filesError = "";
  const [git, filesRes, ws] = await Promise.all([
    api.gitStatus().catch(() => state.git),
    api.files().then((data) => ({ data, err: "" })).catch((err) => ({ data: state.files, err: String(err) })),
    api.workspaceStatus().catch(() => state.workspace),
  ]);
  state.git = git;
  state.files = filesRes.data;
  state.filesError = filesRes.err;
  state.filesLoading = false;
  state.workspace = ws;
  if (state.active) {
    state.contextTel = await api.sessionContext(state.active.id).catch(() => state.contextTel);
  }
}

async function selectSession(id: string) {
  try {
    state.active = await api.getSession(id);
    state.activeId = id;
    state.mode = state.active.agent_mode;
    if (state.active.model) state.model = state.active.model;
    state.effort = (state.active.reasoning_effort as EffortLevel) || "default";
    if (!state.openTabIds.includes(id)) {
      state.openTabIds.push(id);
      persistTabs();
    }
    state.contextTel = await api.sessionContext(id).catch(() => null);
    if (window.innerWidth <= 900) state.sidebarOpen = false;
    render();
  } catch (err) {
    showToast(`Failed to open session: ${err}`);
  }
}

async function newSession() {
  const s = await api.createSession(state.mode, state.model, state.effort === "default" ? undefined : state.effort);
  state.sessions.unshift(s);
  if (!state.openTabIds.includes(s.id)) {
    state.openTabIds.push(s.id);
    persistTabs();
  }
  state.activeId = s.id;
  state.active = s;
  state.streamingText = "";
  state.streamingReasoning = "";
  state.liveTools.clear();
  state.error = "";
  state.contextTel = await api.sessionContext(s.id).catch(() => null);
  render();
}

async function toggleMode() {
  state.mode = state.mode === "build" ? "plan" : "build";
  if (state.active) await api.updateSession(state.active.id, { agent_mode: state.mode });
  render();
}

async function selectModel(model: string) {
  state.model = model;
  await api.updateConfig({ model });
  if (state.active) await api.updateSession(state.active.id, { model });
  state.modal = "none";
  render();
}

async function runSlash(cmd: string) {
  if (cmd === "/terminal") {
    state.terminalOpen = !state.terminalOpen;
    render();
    return;
  }
  if (cmd === "/model") {
    await loadModels();
    state.modal = "models";
    state.modalQuery = "";
    render();
    return;
  }
  if (cmd === "/mode") {
    await toggleMode();
    showToast(`Mode switched to ${state.mode}`);
    return;
  }
  if (cmd === "/pair") {
    await openSettings("servers");
    return;
  }
  if (cmd === "/status") {
    state.serverPopOpen = true;
    state.workspace = await api.workspaceStatus().catch(() => null);
    render();
    return;
  }
  if (cmd === "/init") {
    const res = await api.projectInit();
    state.workspace = await api.workspaceStatus().catch(() => null);
    showToast(`Updated ${res.path.split("/").pop() || "AGENTS.md"}`);
    return;
  }
  if (cmd === "/compact") {
    if (!state.active) {
      showToast("Open a session before running /compact");
      return;
    }
    const res = await api.compactSession(state.active.id);
    state.active = res.session;
    state.contextTel = res.telemetry;
    showToast(`Compacted ${res.compacted_messages} earlier message(s)`);
    render();
    return;
  }
}

async function sendPrompt() {
  const text = state.input.trim();
  if (!text) return;
  if (text.startsWith("/") && !text.includes(" ")) {
    state.input = "";
    await runSlash(text);
    return;
  }
  try {
    state.error = "";
    if (!state.active) await newSession();
    const sid = state.active!.id;
    state.input = "";
    const attachments = [...state.attachments];
    state.attachments = [];
    state.busy = true;
    await api.sendMessage(sid, text, attachments, state.mode, state.model);
    state.active = await api.getSession(sid);
    state.contextTel = await api.sessionContext(sid).catch(() => null);
    render();
  } catch (err) {
    state.busy = false;
    state.error = String(err);
    render();
  }
}

function connectEvents() {
  const es = new EventSource("/v1/events");
  es.onmessage = async (ev) => {
    try {
      const msg = JSON.parse(ev.data);
      const aid = state.active?.id;
      if (msg.type === "message_delta" && msg.session_id === aid) {
        state.busy = true;
        state.streamingText += msg.delta;
        patchLiveStreamDom();
      } else if (msg.type === "reasoning_delta" && msg.session_id === aid) {
        state.busy = true;
        state.streamingReasoning += msg.delta;
        patchLiveStreamDom();
      } else if (msg.type === "tool_updated" && msg.session_id === aid) {
        state.liveTools.set(msg.tool_call_id, {
          id: msg.tool_call_id,
          name: msg.name,
          status: msg.status,
          output: msg.output,
          diff: msg.diff,
          duration_ms: msg.duration_ms,
        });
        patchLiveStreamDom();
      } else if (msg.type === "message_completed" && aid && msg.session_id === aid) {
        state.busy = false;
        state.streamingText = "";
        state.streamingReasoning = "";
        state.liveTools.clear();
        state.active = await api.getSession(aid);
        state.sessions = await api.sessions();
        state.contextTel = await api.sessionContext(aid).catch(() => null);
        state.git = await api.gitStatus().catch(() => state.git);
        render();
      } else if (msg.type === "approval_requested") {
        state.approvals.push(msg.approval);
        render();
      } else if (msg.type === "approval_resolved") {
        state.approvals = state.approvals.filter((a) => a.id !== msg.approval_id);
        render();
      } else if (msg.type === "error" && (!msg.session_id || msg.session_id === aid)) {
        state.busy = false;
        state.error = msg.message;
        render();
      }
    } catch { /* ignore keepalive */ }
  };
  es.onerror = () => {
    setTimeout(() => { es.close(); connectEvents(); }, 2000);
  };
}

window.addEventListener("keydown", (e) => {
  if ((e.ctrlKey || e.metaKey) && (e.key.toLowerCase() === "k" || e.key.toLowerCase() === "p")) {
    e.preventDefault();
    state.modal = "palette";
    state.modalQuery = "";
    render();
  } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "n") {
    e.preventDefault();
    void newSession();
  } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "b") {
    e.preventDefault();
    state.sidebarOpen = !state.sidebarOpen;
    if (window.innerWidth <= 900 && state.sidebarOpen) state.inspectorOpen = false;
    render();
  } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "w") {
    if (state.activeId && state.openTabIds.includes(state.activeId)) {
      e.preventDefault();
      const id = state.activeId;
      state.openTabIds = state.openTabIds.filter((x) => x !== id);
      persistTabs();
      const nextId = state.openTabIds[state.openTabIds.length - 1] ?? null;
      if (nextId) void selectSession(nextId);
      else {
        state.activeId = null;
        state.active = null;
        state.contextTel = null;
        render();
      }
    }
  } else if ((e.ctrlKey || e.metaKey) && e.key >= "1" && e.key <= "9") {
    const idx = Number(e.key) - 1;
    const targetId = state.openTabIds[idx];
    if (targetId) {
      e.preventDefault();
      void selectSession(targetId);
    }
  } else if ((e.ctrlKey || e.metaKey) && e.key === "`") {
    e.preventDefault();
    state.terminalOpen = !state.terminalOpen;
    render();
  } else if (e.key === "Escape") {
    if (state.serverPopOpen) { state.serverPopOpen = false; render(); }
    else if (state.modal !== "none") { state.modal = "none"; render(); }
    else if (state.approvals[0]) {
      const a = state.approvals[0];
      void api.decideApproval(a.id, false, a.args_sha256);
      state.approvals.shift();
      render();
    } else if (window.innerWidth <= 900 && (state.sidebarOpen || state.inspectorOpen)) {
      state.sidebarOpen = false;
      state.inspectorOpen = false;
      render();
    }
  }
});

async function boot() {
  render();
  try {
    const h = await api.health();
    state.projectRoot = h.project_root;
    state.model = h.active_model || "ditch-local";
    state.version = h.version || "0.1.0";
    const [sessions, tel, approvals, git, files, ws, cfg, projs, mdir] = await Promise.all([
      api.sessions(),
      api.telemetry().catch(() => null),
      api.approvals().catch(() => []),
      api.gitStatus().catch(() => state.git),
      api.files().catch(() => []),
      api.workspaceStatus().catch(() => null),
      api.config().catch(() => null),
      api.projects().catch(() => null),
      api.modelsDir().catch(() => null),
    ]);
    state.sessions = sessions;
    state.sessionsLoading = false;
    state.sessionsError = "";
    state.telemetry = tel;
    state.approvals = approvals;
    state.git = git;
    state.files = files;
    state.workspace = ws;
    state.config = cfg;
    if (projs) state.projects = projs.projects;
    if (mdir) {
      state.modelsDir = mdir.models_dir ?? null;
      if (mdir.models_dir) state.modelsDirInput = mdir.models_dir;
      state.selectedModelPath = mdir.selected_model_path ?? null;
      state.discoveredModels = mdir.models ?? [];
    }
    state.openTabIds = state.openTabIds.filter((id) => sessions.some((s) => s.id === id));
    persistTabs();
    connectEvents();
    setInterval(async () => {
      state.telemetry = await api.telemetry().catch(() => state.telemetry);
      patchTelemetryDom();
    }, 6000);
  } catch (err) {
    state.sessionsLoading = false;
    state.sessionsError = String(err);
    state.error = `Cannot reach ditchd: ${err}`;
  }
  render();
}

void boot();
