export type AgentMode = "build" | "plan";

export type MessagePart =
  | { kind: "text"; text: string }
  | { kind: "reasoning"; text: string }
  | {
      kind: "tool_call";
      id: string;
      name: string;
      args_json: string;
      status: "pending" | "awaiting_approval" | "running" | "succeeded" | "denied" | "failed";
      output?: string | null;
      diff?: string | null;
      duration_ms?: number | null;
    }
  | { kind: "error"; message: string };

export interface MessageMeta {
  model?: string | null;
  prompt_tokens?: number | null;
  completion_tokens?: number | null;
  reasoning_tokens?: number | null;
  cache_read_tokens?: number | null;
  cache_write_tokens?: number | null;
  cost_usd?: number | null;
  tokens_per_sec?: number | null;
  duration_ms?: number | null;
}

export interface Message {
  id: string;
  role: "system" | "user" | "assistant" | "tool";
  content: string;
  created_at_unix_ms?: number;
  parts: MessagePart[];
  meta: MessageMeta;
}

export interface Session {
  id: string;
  title: string;
  created_at_unix_ms?: number;
  updated_at_unix_ms: number;
  messages: Message[];
  project_path?: string | null;
  agent_mode: AgentMode;
  model?: string | null;
  reasoning_effort?: string | null;
  compacted_count?: number;
}

export interface ContextTelemetry {
  session_id: string;
  model: string;
  context_limit: number;
  usage_percent: number;
  message_count: number;
  assistant_messages: number;
  input_tokens: number;
  output_tokens: number;
  reasoning_tokens: number;
  cache_read_tokens: number;
  cache_write_tokens: number;
  total_cost_usd: number;
  breakdown_assistant_tokens: number;
  breakdown_tool_tokens: number;
  breakdown_other_tokens: number;
  created_at_unix_ms: number;
  updated_at_unix_ms: number;
  compacted_count: number;
}

export interface PendingApproval {
  id: string;
  session_id: string;
  tool_call_id: string;
  tool_name: string;
  summary: string;
  args_json: string;
  args_sha256: string;
  diff_preview?: string | null;
  expires_at_unix_ms: number;
}

export type KvQuant = "f32" | "f16" | "q8_0";
export type ResidencyPolicy = "full_ram" | "hybrid_kv_budget" | "ssd_stream_experts";

export interface DiscoveredModel {
  path: string;
  relative_path: string;
  name: string;
  family: string;
  architecture: string;
  file_size_bytes: number;
  context_length: number;
  layer_count: number;
  embedding_dim: number;
  head_count: number;
  kv_head_count: number;
  expert_count: number;
  expert_used_count: number;
  sliding_window: number;
  ssm_state_size: number;
  vocab_size: number;
  kv_bytes_estimate: number;
  recurrent_bytes_estimate: number;
  reserve_bytes: number;
  residency_policy: ResidencyPolicy;
  fits_in_ram: boolean;
  quant_summary: string;
  shard_count?: number;
  shard_paths?: string[];
  shard_incomplete?: boolean;
  engine_supported?: boolean;
  unsupported_reason?: string | null;
}

export interface ModelsDirResponse {
  models_dir: string | null;
  selected_model_path: string | null;
  models: DiscoveredModel[];
  error?: string;
}

export interface EngineCapabilities {
  logical_cores: number;
  total_ram_bytes: number;
  available_ram_bytes: number;
  has_sse2?: boolean;
  has_avx2?: boolean;
  has_avx512?: boolean;
  has_f16c?: boolean;
  has_neon?: boolean;
  has_vulkan?: boolean;
  has_mlx?: boolean;
  has_npu?: boolean;
}

export interface EngineHardware {
  physical_cores?: number | null;
  has_f16c?: boolean;
  vulkan_device?: string | null;
  vulkan_memory_bytes?: number | null;
}

export interface NativeEngineMetrics {
  active_backend: string;
  power_mode: string;
  worker_threads: number;
  dory_loop_count: number;
  ssd_stream_enabled: boolean;
  bottleneck: string;
  io_ns: number;
  cpu_ns: number;
  vk_ns: number;
  npu_ns: number;
  sync_ns: number;
}

export interface EngineTelemetry {
  backend?: string;
  power_mode?: string;
  dory_loops?: number;
  memory_reserve_mb?: number;
  ssd_offload?: boolean;
  models_dir?: string | null;
  selected_model_path?: string | null;
  kv_quant?: KvQuant;
  model_loaded?: boolean;
  loaded_model_path?: string;
  load_error?: string | null;
  capabilities?: EngineCapabilities;
  hardware?: EngineHardware;
  telemetry?: NativeEngineMetrics | null;
}

export interface TelemetrySnapshot {
  cpu_usage_percent: number | null;
  cpu_cores: number;
  memory_used_mib: number;
  memory_total_mib: number;
  battery_percent: number | null;
  on_ac_power: boolean | null;
  max_temp_celsius: number | null;
  inference_endpoint: string;
  inference_reachable: boolean;
  active_model: string | null;
  engine?: EngineTelemetry;
}

export interface RuntimeConfig {
  api_base: string;
  model: string;
  has_api_key: boolean;
  default_mode: AgentMode;
  auto_approve_reads: boolean;
  auto_accept_permissions?: boolean;
  context_limit?: number;
  engine_backend?: "auto" | "cpu" | "vulkan" | "mlx" | "npu";
  power_mode?: "performance" | "balanced" | "battery" | "quiet";
  dory_loops?: number;
  memory_reserve_mb?: number;
  ssd_offload?: boolean;
  models_dir?: string | null;
  selected_model_path?: string | null;
  kv_quant?: KvQuant;
  theme: "dark" | "light" | "system";
}

export interface ProviderEntry {
  id: string;
  name: string;
  api_base: string;
  api_key_env?: string | null;
  has_api_key: boolean;
  kind: string;
  enabled: boolean;
  default_model?: string | null;
  context_limit?: number | null;
}

export interface GitChange {
  status: string;
  path: string;
}

export interface GitInfo {
  is_repo: boolean;
  branch: string | null;
  changes: GitChange[];
}

export interface WorkspaceStatus {
  project_root: string;
  config_path: string | null;
  agents_md_present: boolean;
  mcp_servers: { name: string; transport: string; target: string; enabled: boolean; status: string }[];
  lsp_servers: { name: string; transport: string; target: string; enabled: boolean; status: string }[];
  plugins: string[];
  skills: { name: string; description: string; path: string }[];
  loaded_at_unix_ms: number;
}

export interface ProjectEntry {
  name: string;
  path: string;
  is_git: boolean;
  branch: string | null;
}

export interface DeviceInfo {
  id: string;
  name: string;
  created_at_unix_ms: number;
  last_seen_unix_ms: number;
}

const json = async <T>(url: string, init?: RequestInit): Promise<T> => {
  const res = await fetch(url, {
    ...init,
    headers: {
      "Content-Type": "application/json",
      "X-Ditch-Client": "desktop-ui",
      ...(init?.headers ?? {}),
    },
  });
  if (!res.ok) throw new Error(`${res.status} ${await res.text()}`);
  if (res.status === 204) return undefined as T;
  return (await res.json()) as T;
};

export const api = {
  health: () =>
    json<{ project_root: string; active_model: string; inference_endpoint: string; version: string }>("/v1/health"),
  sessions: (q = "") => json<Session[]>(`/v1/sessions${q ? `?q=${encodeURIComponent(q)}` : ""}`),
  createSession: (agent_mode: AgentMode, model?: string, reasoning_effort?: string) =>
    json<Session>("/v1/sessions", { method: "POST", body: JSON.stringify({ agent_mode, model, reasoning_effort }) }),
  getSession: (id: string) => json<Session>(`/v1/sessions/${id}`),
  updateSession: (
    id: string,
    body: Partial<{ title: string; agent_mode: AgentMode; model: string; reasoning_effort: string }>,
  ) => json<Session>(`/v1/sessions/${id}`, { method: "PATCH", body: JSON.stringify(body) }),
  deleteSession: (id: string) => json<void>(`/v1/sessions/${id}`, { method: "DELETE" }),
  sessionContext: (id: string) => json<ContextTelemetry>(`/v1/sessions/${id}/context`),
  compactSession: (id: string) =>
    json<{ compacted_messages: number; telemetry: ContextTelemetry; session: Session }>(
      `/v1/sessions/${id}/compact`,
      { method: "POST" },
    ),
  sendMessage: (id: string, content: string, attachments: string[], agent_mode: AgentMode, model?: string) =>
    json<Message>(`/v1/sessions/${id}/messages`, {
      method: "POST",
      body: JSON.stringify({ content, attachments, agent_mode, model }),
    }),
  abort: (id: string) => json<{ cancelled: boolean }>(`/v1/sessions/${id}/abort`, { method: "POST" }),
  models: () =>
    json<{
      active_model: string;
      endpoint: string;
      context_limit?: number;
      models_dir?: string | null;
      selected_model_path?: string | null;
      kv_quant?: KvQuant;
      models: (DiscoveredModel | { id: string; owned_by?: string })[];
      error?: string;
    }>("/v1/models"),
  modelsDir: () => json<ModelsDirResponse>("/v1/models/dir"),
  setModelsDir: (path: string) =>
    json<{ models_dir: string; models: DiscoveredModel[]; error?: string }>("/v1/models/dir", {
      method: "POST",
      body: JSON.stringify({ path }),
    }),
  selectModelFile: (path: string) =>
    json<{
      active_model: string;
      selected_model_path: string;
      model_loaded?: boolean;
      load_error?: string | null;
      active_backend?: string;
      model_info: DiscoveredModel;
    }>("/v1/models/select", {
      method: "POST",
      body: JSON.stringify({ path }),
    }),
  providers: () => json<ProviderEntry[]>("/v1/providers"),
  upsertProvider: (p: ProviderEntry) =>
    json<ProviderEntry[]>("/v1/providers", { method: "POST", body: JSON.stringify(p) }),
  files: (q = "") => json<string[]>(`/v1/files${q ? `?q=${encodeURIComponent(q)}` : ""}`),
  fileContent: (path: string) =>
    json<{ path: string; content: string }>(`/v1/files/content?path=${encodeURIComponent(path)}`),
  gitStatus: () => json<GitInfo>("/v1/git/status"),
  gitDiff: (path?: string) =>
    json<{ diff: string }>(`/v1/git/diff${path ? `?path=${encodeURIComponent(path)}` : ""}`),
  gitInit: () => json<{ message: string; git?: GitInfo }>("/v1/git/init", { method: "POST" }),
  workspaceStatus: () => json<WorkspaceStatus>("/v1/workspace/status"),
  workspaceReload: () => json<WorkspaceStatus>("/v1/workspace/reload", { method: "POST" }),
  projectInit: () => json<{ path: string; content: string }>("/v1/project/init", { method: "POST" }),
  projects: () => json<{ active: string; projects: ProjectEntry[] }>("/v1/projects"),
  addProject: (path: string) => json<ProjectEntry>("/v1/projects", { method: "POST", body: JSON.stringify({ path }) }),
  selectProject: (path: string) =>
    json<{ project_root: string; git: GitInfo }>("/v1/projects/select", { method: "POST", body: JSON.stringify({ path }) }),
  terminalExec: (command: string, shell?: string) =>
    json<{ exit_code: number; output: string; duration_ms: number; cwd: string }>("/v1/terminal/exec", {
      method: "POST",
      body: JSON.stringify({ command, shell }),
    }),
  config: () => json<RuntimeConfig>("/v1/config"),
  updateConfig: (
    body: Partial<{
      model: string;
      default_mode: AgentMode;
      auto_accept_permissions: boolean;
      context_limit: number;
      engine_backend: "auto" | "cpu" | "vulkan" | "mlx" | "npu";
      power_mode: "performance" | "balanced" | "battery" | "quiet";
      dory_loops: number;
      memory_reserve_mb: number;
      ssd_offload: boolean;
      models_dir: string | null;
      selected_model_path: string | null;
      kv_quant: KvQuant;
      theme: string;
    }>,
  ) => json<RuntimeConfig>("/v1/config", { method: "PATCH", body: JSON.stringify(body) }),
  telemetry: () => json<TelemetrySnapshot>("/v1/telemetry"),
  approvals: () => json<PendingApproval[]>("/v1/approvals"),
  decideApproval: (id: string, approved: boolean, args_sha256: string) =>
    json<unknown>(`/v1/approvals/${id}/decide`, { method: "POST", body: JSON.stringify({ approved, args_sha256 }) }),
  pairStart: () =>
    json<{
      code: string;
      expires_at_unix_ms: number;
      suggested_url: string;
      host_name?: string;
      qr_payload?: string;
      qr_svg?: string;
    }>("/v1/pair/start", { method: "POST" }),
  devices: () => json<DeviceInfo[]>("/v1/devices"),
  revokeDevice: (id: string) => json<void>(`/v1/devices/${id}`, { method: "DELETE" }),
};
