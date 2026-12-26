import type {
  AgentMode,
  ContextTelemetry,
  DeviceInfo,
  DiscoveredModel,
  GitInfo,
  PendingApproval,
  ProjectEntry,
  ProviderEntry,
  ResidencyPolicy,
  RuntimeConfig,
  Session,
  TelemetrySnapshot,
  WorkspaceStatus,
} from "./api";

export type ModalKind = "none" | "palette" | "settings" | "files" | "models" | "projects";
export type SettingsTab = "general" | "display" | "advanced" | "shortcuts" | "servers" | "providers" | "models";
export type InspectorTab = "files" | "context";
export type ServerPopTab = "mcp" | "lsp" | "plugins" | "engine";
export type EffortLevel = "default" | "low" | "medium" | "high";

export interface DesktopPrefs {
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

export interface TermEntry {
  cmd: string;
  output: string;
  exitCode: number;
  durationMs: number;
}

export interface TermTab {
  id: string;
  title: string;
  entries: TermEntry[];
  input: string;
  busy: boolean;
}

export const MIN_CONTEXT_LIMIT = 1024;
export const MAX_CONTEXT_LIMIT = 128000;
export const DEFAULT_CONTEXT_LIMIT = 32768;

export const DEFAULT_PREFS: DesktopPrefs = {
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

export const SLASH_COMMANDS = [
  { cmd: "/compact", desc: "Summarize earlier turns to reduce context usage" },
  { cmd: "/init", desc: "Generate or refresh workspace AGENTS.md rules" },
  { cmd: "/terminal", desc: "Toggle integrated bottom terminal drawer" },
  { cmd: "/model", desc: "Quick-switch active model" },
  { cmd: "/models-dir", desc: "Select local GGUF models folder" },
  { cmd: "/mode", desc: "Toggle between Build and Plan mode" },
  { cmd: "/status", desc: "Show hardware telemetry & server status" },
  { cmd: "/pair", desc: "Open Android companion pairing" },
];

export const SHORTCUTS = [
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

export function loadPrefs(): DesktopPrefs {
  try {
    const raw = localStorage.getItem("ditch-desktop-prefs");
    if (raw) return { ...DEFAULT_PREFS, ...JSON.parse(raw) };
  } catch { /* ignore invalid stored prefs */ }
  const legacyTheme = localStorage.getItem("ditch-theme");
  return { ...DEFAULT_PREFS, theme: legacyTheme === "light" ? "light" : "dark" };
}

export function savePrefs(p: DesktopPrefs) {
  localStorage.setItem("ditch-desktop-prefs", JSON.stringify(p));
  localStorage.setItem("ditch-theme", p.theme);
}

export function loadOpenTabs(): string[] {
  try {
    const raw = localStorage.getItem("ditch-open-tabs");
    return raw ? (JSON.parse(raw) as string[]) : [];
  } catch {
    return [];
  }
}

export const state = {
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

export function persistTabs() {
  localStorage.setItem("ditch-open-tabs", JSON.stringify(state.openTabIds));
}

export const esc = (s: string) =>
  s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

export function fmtTime(ms?: number): string {
  if (!ms) return "--";
  try {
    return new Date(ms).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  } catch {
    return "--";
  }
}

export function fmtNum(n: number): string {
  return n.toLocaleString();
}

export function fmtBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const gib = bytes / (1024 * 1024 * 1024);
  if (gib >= 1) return `${gib.toFixed(gib >= 10 ? 1 : 2)} GB`;
  const mib = bytes / (1024 * 1024);
  if (mib >= 1) return `${mib.toFixed(mib >= 100 ? 0 : 1)} MB`;
  return `${Math.round(bytes / 1024)} KB`;
}

export function fmtNs(ns: number): string {
  if (!Number.isFinite(ns) || ns <= 0) return "0 us";
  if (ns >= 1_000_000) return `${(ns / 1_000_000).toFixed(1)} ms`;
  return `${Math.round(ns / 1_000)} us`;
}

export function residencyLabel(policy: ResidencyPolicy): string {
  if (policy === "full_ram") return "Full RAM";
  if (policy === "hybrid_kv_budget") return "KV Budget";
  return "SSD Stream";
}

export function residencyClass(policy: ResidencyPolicy): string {
  return policy === "full_ram" ? "ok" : "warn";
}

export function approxTokens(text: string): number {
  return text.length ? Math.ceil(text.length / 4) : 0;
}

export function projectBaseName(p: string): string {
  const parts = p.replace(/\\/g, "/").split("/").filter(Boolean);
  return parts[parts.length - 1] || p || "Project";
}

export function statusClass(status: string): string {
  if (status === "succeeded") return "status-ok";
  if (status === "denied" || status === "failed") return "status-err";
  return "status-warn";
}

export function selectedDiscoveredModel(): DiscoveredModel | null {
  if (!state.selectedModelPath) return null;
  return state.discoveredModels.find((m) => m.path === state.selectedModelPath) ?? null;
}

export function engineStatusLine(): string {
  const eng = state.telemetry?.engine;
  if (!eng) {
    const backend = state.config?.engine_backend ?? "auto";
    const power = state.config?.power_mode ?? "balanced";
    return `${backend} · ${power}`;
  }
  const metrics = eng.telemetry;
  const bits = [
    metrics?.active_backend || eng.backend || "auto",
    metrics?.worker_threads ? `${metrics.worker_threads}t` : null,
    metrics?.power_mode || eng.power_mode || "balanced",
    metrics?.bottleneck || null,
  ].filter(Boolean);
  return bits.join(" · ");
}
