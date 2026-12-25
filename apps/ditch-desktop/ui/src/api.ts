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
  tokens_per_sec?: number | null;
  duration_ms?: number | null;
}

export interface Message {
  id: string;
  role: "system" | "user" | "assistant" | "tool";
  content: string;
  parts: MessagePart[];
  meta: MessageMeta;
}

export interface Session {
  id: string;
  title: string;
  updated_at_unix_ms: number;
  messages: Message[];
  agent_mode: AgentMode;
  model?: string | null;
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
}

export interface RuntimeConfig {
  api_base: string;
  model: string;
  has_api_key: boolean;
  default_mode: AgentMode;
  auto_approve_reads: boolean;
  theme: "dark" | "light" | "system";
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
    headers: { "Content-Type": "application/json", ...(init?.headers ?? {}) },
  });
  if (!res.ok) throw new Error(`${res.status} ${await res.text()}`);
  if (res.status === 204) return undefined as T;
  return (await res.json()) as T;
};

export const api = {
  health: () => json<{ project_root: string; active_model: string; inference_endpoint: string; version: string }>("/v1/health"),
  sessions: (q = "") => json<Session[]>(`/v1/sessions${q ? `?q=${encodeURIComponent(q)}` : ""}`),
  createSession: (agent_mode: AgentMode) => json<Session>("/v1/sessions", { method: "POST", body: JSON.stringify({ agent_mode }) }),
  getSession: (id: string) => json<Session>(`/v1/sessions/${id}`),
  updateSession: (id: string, body: Partial<{ title: string; agent_mode: AgentMode; model: string }>) =>
    json<Session>(`/v1/sessions/${id}`, { method: "PATCH", body: JSON.stringify(body) }),
  deleteSession: (id: string) => json<void>(`/v1/sessions/${id}`, { method: "DELETE" }),
  sendMessage: (id: string, content: string, attachments: string[], agent_mode: AgentMode) =>
    json<Message>(`/v1/sessions/${id}/messages`, { method: "POST", body: JSON.stringify({ content, attachments, agent_mode }) }),
  abort: (id: string) => json<{ cancelled: boolean }>(`/v1/sessions/${id}/abort`, { method: "POST" }),
  models: () => json<{ active_model: string; endpoint: string; models: { id: string }[]; error?: string }>("/v1/models"),
  files: (q = "") => json<string[]>(`/v1/files${q ? `?q=${encodeURIComponent(q)}` : ""}`),
  config: () => json<RuntimeConfig>("/v1/config"),
  updateConfig: (body: Partial<{ api_base: string; model: string; api_key: string; theme: string }>) =>
    json<RuntimeConfig>("/v1/config", { method: "PATCH", body: JSON.stringify(body) }),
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
