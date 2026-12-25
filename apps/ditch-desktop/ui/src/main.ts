import { api, type AgentMode, type DeviceInfo, type PendingApproval, type RuntimeConfig, type Session, type TelemetrySnapshot } from "./api";

type ModalKind = "none" | "palette" | "settings" | "files" | "models";

const state = {
  projectRoot: "",
  sessions: [] as Session[],
  active: null as Session | null,
  search: "",
  sidebarOpen: window.innerWidth > 820,
  mode: "build" as AgentMode,
  model: "local-model",
  models: [] as string[],
  files: [] as string[],
  attachments: [] as string[],
  input: "",
  streamingText: "",
  streamingReasoning: "",
  liveTools: new Map<string, { id: string; name: string; status: string; output?: string | null; diff?: string | null; duration_ms?: number | null }>(),
  busy: false,
  error: "",
  telemetry: null as TelemetrySnapshot | null,
  config: null as RuntimeConfig | null,
  devices: [] as DeviceInfo[],
  pairInfo: null as { code: string; suggested_url: string; host_name?: string; qr_payload?: string; qr_svg?: string } | null,
  approvals: [] as PendingApproval[],
  modal: "none" as ModalKind,
  modalQuery: "",
  theme: (localStorage.getItem("ditch-theme") as "dark" | "light") || "dark",
};

const app = document.getElementById("app")!;

const esc = (s: string) =>
  s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

function renderDiff(diff: string): string {
  return diff
    .split("\n")
    .map((line) => {
      const cls = line.startsWith("+") && !line.startsWith("+++")
        ? "diff-add"
        : line.startsWith("-") && !line.startsWith("---")
        ? "diff-del"
        : line.startsWith("@@")
        ? "diff-hunk"
        : "";
      return `<div class="${cls}">${esc(line)}</div>`;
    })
    .join("");
}

function renderMarkdown(text: string): string {
  const parts = text.split(/```/);
  return parts
    .map((chunk, i) => {
      if (i % 2 === 1) {
        const nl = chunk.indexOf("\n");
        const code = nl >= 0 ? chunk.slice(nl + 1) : chunk;
        return `<pre><code>${esc(code)}</code></pre>`;
      }
      return chunk
        .split(/\n{2,}/)
        .filter((p) => p.length > 0)
        .map((p) => `<p>${esc(p).replace(/`([^`]+)`/g, "<code>$1</code>")}</p>`)
        .join("");
    })
    .join("");
}

function statusClass(status: string): string {
  if (status === "succeeded") return "status-ok";
  if (status === "denied" || status === "failed") return "status-err";
  return "status-warn";
}

function applyTheme() {
  document.documentElement.setAttribute("data-theme", state.theme);
  localStorage.setItem("ditch-theme", state.theme);
}

function render() {
  applyTheme();
  const pendingApproval = state.approvals[0];
  const tel = state.telemetry;
  const filteredSessions = state.search
    ? state.sessions.filter((s) => s.title.toLowerCase().includes(state.search.toLowerCase()))
    : state.sessions;

  app.innerHTML = `
    <div class="shell ${state.sidebarOpen ? "" : "sidebar-collapsed"}">
      <aside class="sidebar" aria-label="Sessions">
        <div class="sidebar-head">
          <span class="brand">
            <svg class="brand-mark" viewBox="0 0 64 64" aria-hidden="true" focusable="false"><g fill="currentColor"><circle cx="12" cy="12" r="3.1"/><circle cx="22" cy="12" r="3.1"/><circle cx="32" cy="12" r="3.1"/><circle cx="42" cy="12" r="3.1"/><circle cx="12" cy="22" r="3.1"/><circle cx="42" cy="22" r="3.1"/><circle cx="12" cy="32" r="3.1"/><circle cx="42" cy="32" r="3.1"/><circle cx="12" cy="42" r="3.1"/><circle cx="42" cy="42" r="3.1"/><circle cx="12" cy="52" r="3.1"/><circle cx="22" cy="52" r="3.1"/><circle cx="32" cy="52" r="3.1"/><circle cx="42" cy="52" r="3.1"/></g><circle cx="52" cy="12" r="3.1" fill="#d83a32"/></svg>
            <span>ditch<span style="color:#d83a32">.</span>dGPU</span>
          </span>
          <button type="button" class="btn btn-primary" id="btn-new-session">New</button>
        </div>
        <div class="sidebar-search">
          <label for="session-search" class="sr-only">Filter sessions</label>
          <input id="session-search" type="search" placeholder="Search sessions" value="${esc(state.search)}" />
        </div>
        <div class="session-list">
          ${filteredSessions.length === 0
            ? `<div style="padding:12px;color:var(--text-muted);font-size:12px;">No sessions yet. Select New to start.</div>`
            : filteredSessions
                .map(
                  (s) => `
              <button type="button" class="session-item ${state.active?.id === s.id ? "active" : ""}" data-sid="${s.id}">
                <span class="session-title">${esc(s.title)}</span>
              </button>`
                )
                .join("")}
        </div>
        <div class="sidebar-foot">
          <div class="telemetry-grid">
            <span>CPU</span><span>${tel?.cpu_usage_percent != null ? `${tel.cpu_usage_percent.toFixed(0)}%` : "Unavailable"}</span>
            <span>RAM</span><span>${tel ? `${tel.memory_used_mib}/${tel.memory_total_mib} MiB` : "Unavailable"}</span>
            <span>BAT</span><span>${tel?.battery_percent != null ? `${tel.battery_percent}%${tel.on_ac_power ? " AC" : ""}` : "Unavailable"}</span>
            <span>TEMP</span><span>${tel?.max_temp_celsius != null ? `${tel.max_temp_celsius.toFixed(0)} C` : "Unavailable"}</span>
          </div>
          <div style="display:flex;gap:6px;">
            <button type="button" class="btn" id="btn-open-settings" style="flex:1;">Settings</button>
            <button type="button" class="btn" id="btn-theme-toggle">${state.theme === "dark" ? "Light" : "Dark"}</button>
          </div>
        </div>
      </aside>

      <main class="main">
        <header class="topbar">
          <div class="topbar-left">
            <button type="button" class="btn" id="btn-toggle-sidebar" aria-expanded="${state.sidebarOpen}" aria-label="Toggle session sidebar">${state.sidebarOpen ? "Hide" : "Menu"}</button>
            <span class="topbar-title">${esc(state.active?.title ?? "New session")}</span>
          </div>
          <div class="topbar-right">
            <button type="button" class="btn" id="btn-mode-toggle">${state.mode === "build" ? "Build" : "Plan"}</button>
            <button type="button" class="btn" id="btn-open-models">${esc(state.model)}</button>
            <button type="button" class="btn" id="btn-open-palette">Commands</button>
          </div>
        </header>

        <section class="transcript" id="transcript" aria-live="polite">
          <div class="transcript-inner">
            ${state.error ? `<div class="msg" style="border-color:var(--error);color:var(--error);">Error: ${esc(state.error)}</div>` : ""}
            ${!state.active || (state.active.messages.length === 0 && !state.busy)
              ? `<div class="empty-state">
                  <h1>Local engineering workspace</h1>
                  <p>Describe a task below to inspect, edit, and verify this repository.</p>
                  <p>Endpoint: ${tel?.inference_reachable ? "reachable" : "unreachable (start local OpenAI-compatible server or update Settings)"}</p>
                  <div class="empty-meta">${esc(state.projectRoot || "Connecting to ditchd...")}</div>
                </div>`
              : state.active.messages
                  .filter((m) => m.role === "user" || m.role === "assistant")
                  .map((m) => {
                    if (m.role === "user") {
                      return `<article class="msg msg-user"><div class="msg-head"><span class="msg-role">You</span></div><div class="msg-body">${renderMarkdown(m.content)}</div></article>`;
                    }
                    const metaBits = [m.meta.model, m.meta.tokens_per_sec ? `${m.meta.tokens_per_sec.toFixed(1)} tok/s` : null]
                      .filter(Boolean)
                      .join(" · ");
                    const body = m.parts
                      .map((p) => {
                        if (p.kind === "text") return `<div class="msg-body">${renderMarkdown(p.text)}</div>`;
                        if (p.kind === "reasoning") return `<details class="thinking"><summary><span>Reasoning</span></summary><pre class="tool-body">${esc(p.text)}</pre></details>`;
                        if (p.kind === "error") return `<div style="color:var(--error);margin-top:6px;">${esc(p.message)}</div>`;
                        return `<details class="tool-card"${p.diff ? " open" : ""}>
                          <summary><span>${esc(p.name)}</span><span class="${statusClass(p.status)}">${esc(p.status)}${p.duration_ms ? ` (${p.duration_ms}ms)` : ""}</span></summary>
                          ${p.diff ? `<div class="tool-body">${renderDiff(p.diff)}</div>` : p.output ? `<pre class="tool-body">${esc(p.output)}</pre>` : ""}
                        </details>`;
                      })
                      .join("");
                    return `<article class="msg"><div class="msg-head"><span class="msg-role">Assistant</span><span>${esc(metaBits)}</span></div>${body}</article>`;
                  })
                  .join("")}
            ${state.busy || state.streamingText || state.liveTools.size > 0
              ? `<article class="msg">
                  <div class="msg-head"><span class="msg-role">Assistant</span><span class="status-warn">streaming</span></div>
                  ${state.streamingReasoning ? `<details class="thinking"><summary>Reasoning</summary><pre class="tool-body">${esc(state.streamingReasoning)}</pre></details>` : ""}
                  ${state.streamingText ? `<div class="msg-body">${renderMarkdown(state.streamingText)}</div>` : ""}
                  ${Array.from(state.liveTools.values())
                    .map(
                      (t) => `<details class="tool-card" open>
                        <summary><span>${esc(t.name)}</span><span class="${statusClass(t.status)}">${esc(t.status)}</span></summary>
                        ${t.diff ? `<div class="tool-body">${renderDiff(t.diff)}</div>` : t.output ? `<pre class="tool-body">${esc(t.output)}</pre>` : ""}
                      </details>`
                    )
                    .join("")}
                </article>`
              : ""}
          </div>
        </section>

        <footer class="composer-wrap">
          <div class="composer-inner">
            ${state.attachments.length > 0
              ? `<div class="composer-attachments">${state.attachments
                  .map((f) => `<span class="chip">${esc(f)} <button type="button" class="btn" style="padding:0 4px;min-height:auto;" data-rm-file="${esc(f)}" aria-label="Remove ${esc(f)}">x</button></span>`)
                  .join("")}</div>`
              : ""}
            <div class="composer-box">
              <textarea id="composer" placeholder="Ask to inspect, edit, or test code...">${esc(state.input)}</textarea>
              ${state.busy
                ? `<button type="button" class="btn btn-danger" id="btn-stop">Stop</button>`
                : `<button type="button" class="btn btn-primary" id="btn-send">Send</button>`}
            </div>
            <div class="composer-hints">
              <span>Enter send · Shift+Enter newline · Ctrl+K commands · Tab mode</span>
              <button type="button" class="btn" id="btn-attach-file">Attach file</button>
            </div>
          </div>
        </footer>
      </main>
    </div>

    ${pendingApproval ? renderApprovalModal(pendingApproval) : ""}
    ${state.modal !== "none" ? renderModal() : ""}
  `;

  bindEvents();
  const tr = document.getElementById("transcript");
  if (tr && state.busy) tr.scrollTop = tr.scrollHeight;
}

function renderApprovalModal(req: PendingApproval): string {
  return `
    <div class="modal-backdrop" role="dialog" aria-modal="true" aria-label="Approval required">
      <div class="modal">
        <h2>Approval required: ${esc(req.summary)}</h2>
        <div style="font-size:12px;font-family:var(--font-mono);color:var(--text-muted);">Tool: ${esc(req.tool_name)} · SHA-256: ${esc(req.args_sha256.slice(0, 16))}</div>
        ${req.diff_preview ? `<div class="tool-body" style="border:1px solid var(--border);">${renderDiff(req.diff_preview)}</div>` : `<pre class="tool-body" style="border:1px solid var(--border);">${esc(req.args_json)}</pre>`}
        <div class="modal-actions">
          <button type="button" class="btn btn-danger" id="btn-deny-approval">Deny</button>
          <button type="button" class="btn btn-primary" id="btn-allow-approval">Approve once</button>
        </div>
      </div>
    </div>`;
}

function renderModal(): string {
  if (state.modal === "palette") {
    const cmds = [
      { id: "new", label: "New session", hint: "Ctrl+N" },
      { id: "mode", label: "Switch Build / Plan mode", hint: "Tab" },
      { id: "models", label: "Select model", hint: "" },
      { id: "files", label: "Attach project file", hint: "" },
      { id: "theme", label: "Toggle dark / light theme", hint: "" },
      { id: "settings", label: "Settings and mobile pairing", hint: "" },
      ...(state.active ? [{ id: "delete", label: "Delete current session", hint: "" }] : []),
    ].filter((c) => !state.modalQuery || c.label.toLowerCase().includes(state.modalQuery.toLowerCase()));
    return `<div class="modal-backdrop" id="modal-close"><div class="modal" role="dialog" aria-modal="true" aria-label="Command palette">
      <h2>Commands</h2>
      <div class="field"><input id="modal-query" placeholder="Filter commands" value="${esc(state.modalQuery)}" /></div>
      <div class="palette-list">${cmds.map((c) => `<button type="button" class="palette-item" data-cmd="${c.id}"><span>${esc(c.label)}</span><span style="color:var(--text-muted);">${esc(c.hint)}</span></button>`).join("")}</div>
      <div class="modal-actions"><button type="button" class="btn" id="btn-modal-cancel">Close</button></div>
    </div></div>`;
  }
  if (state.modal === "models") {
    const list = state.models.filter((m) => !state.modalQuery || m.toLowerCase().includes(state.modalQuery.toLowerCase()));
    return `<div class="modal-backdrop" id="modal-close"><div class="modal" role="dialog" aria-modal="true" aria-label="Select model">
      <h2>Select model</h2>
      <div class="field"><label for="modal-query">Model ID</label><input id="modal-query" placeholder="Search or enter model ID" value="${esc(state.modalQuery)}" /></div>
      <div class="palette-list">${list.length ? list.map((m) => `<button type="button" class="palette-item" data-model="${esc(m)}">${esc(m)}</button>`).join("") : `<div style="color:var(--text-muted);font-size:12px;padding:8px;">No models returned by endpoint. Type an ID above and press Save.</div>`}</div>
      <div class="modal-actions">
        <button type="button" class="btn" id="btn-modal-cancel">Close</button>
        <button type="button" class="btn btn-primary" id="btn-save-model">Use typed ID</button>
      </div>
    </div></div>`;
  }
  if (state.modal === "files") {
    const list = state.files.filter((f) => !state.modalQuery || f.toLowerCase().includes(state.modalQuery.toLowerCase())).slice(0, 60);
    return `<div class="modal-backdrop" id="modal-close"><div class="modal" role="dialog" aria-modal="true" aria-label="Attach file">
      <h2>Attach file</h2>
      <div class="field"><input id="modal-query" placeholder="Filter project files" value="${esc(state.modalQuery)}" /></div>
      <div class="palette-list">${list.map((f) => `<button type="button" class="palette-item" data-file="${esc(f)}">${esc(f)}</button>`).join("")}</div>
      <div class="modal-actions"><button type="button" class="btn" id="btn-modal-cancel">Close</button></div>
    </div></div>`;
  }
  return `<div class="modal-backdrop" id="modal-close"><div class="modal" role="dialog" aria-modal="true" aria-label="Settings">
    <h2>Settings</h2>
    <div class="field"><label for="cfg-api-base">OpenAI-compatible API base</label><input id="cfg-api-base" value="${esc(state.config?.api_base ?? "")}" /></div>
    <div class="field"><label for="cfg-model">Default model</label><input id="cfg-model" value="${esc(state.config?.model ?? state.model)}" /></div>
    <div class="field"><label for="cfg-api-key">API key (optional, leave blank to keep)</label><input id="cfg-api-key" type="password" placeholder="${state.config?.has_api_key ? "Key configured" : "Not set"}" /></div>
    <div class="field">
      <label>Android companion pairing</label>
      <div style="display:flex;gap:8px;align-items:center;">
        <button type="button" class="btn" id="btn-pair-start">Generate pairing code</button>
      </div>
      ${state.pairInfo ? `<div class="pair-box" style="margin-top:8px;text-align:center;">
        ${state.pairInfo.qr_svg ? `<div style="display:inline-block;background:#fff;padding:10px;border-radius:8px;margin-bottom:8px;">${state.pairInfo.qr_svg}</div><br/>` : ""}
        <span>Scan with your phone camera to connect instantly.</span><br/>
        Code: <strong>${esc(state.pairInfo.code)}</strong> · ${esc(state.pairInfo.suggested_url)}<br/>
        <span style="color:var(--text-muted);">Expires in 5 minutes.</span>
      </div>` : ""}
      ${state.devices.length ? `<div style="margin-top:8px;display:flex;flex-direction:column;gap:4px;">${state.devices.map((d) => `<div style="display:flex;justify-content:space-between;align-items:center;font-size:12px;"><span>${esc(d.name)}</span><button type="button" class="btn btn-danger" data-revoke="${d.id}">Revoke</button></div>`).join("")}</div>` : ""}
    </div>
    <div class="modal-actions">
      <button type="button" class="btn" id="btn-modal-cancel">Close</button>
      <button type="button" class="btn btn-primary" id="btn-save-settings">Save</button>
    </div>
  </div></div>`;
}

function bindEvents() {
  document.getElementById("btn-toggle-sidebar")?.addEventListener("click", () => { state.sidebarOpen = !state.sidebarOpen; render(); });
  document.getElementById("btn-new-session")?.addEventListener("click", async () => { await newSession(); });
  document.getElementById("btn-theme-toggle")?.addEventListener("click", () => { state.theme = state.theme === "dark" ? "light" : "dark"; render(); });
  document.getElementById("btn-mode-toggle")?.addEventListener("click", async () => { await toggleMode(); });
  document.getElementById("btn-open-palette")?.addEventListener("click", () => { state.modal = "palette"; state.modalQuery = ""; render(); });
  document.getElementById("btn-open-models")?.addEventListener("click", async () => {
    const m = await api.models().catch(() => null);
    if (m) state.models = m.models.map((x) => x.id);
    state.modal = "models"; state.modalQuery = ""; render();
  });
  document.getElementById("btn-attach-file")?.addEventListener("click", async () => {
    state.files = await api.files().catch(() => []);
    state.modal = "files"; state.modalQuery = ""; render();
  });
  document.getElementById("btn-open-settings")?.addEventListener("click", async () => {
    state.config = await api.config().catch(() => null);
    state.devices = await api.devices().catch(() => []);
    state.modal = "settings"; render();
  });
  document.getElementById("session-search")?.addEventListener("input", (e) => {
    state.search = (e.target as HTMLInputElement).value;
    render();
  });
  document.querySelectorAll<HTMLButtonElement>("[data-sid]").forEach((el) => {
    el.addEventListener("click", async () => {
      state.active = await api.getSession(el.dataset.sid!);
      state.mode = state.active.agent_mode;
      if (state.active.model) state.model = state.active.model;
      if (window.innerWidth <= 820) state.sidebarOpen = false;
      render();
    });
  });
  document.querySelectorAll<HTMLButtonElement>("[data-rm-file]").forEach((el) => {
    el.addEventListener("click", () => {
      state.attachments = state.attachments.filter((f) => f !== el.dataset.rmFile);
      render();
    });
  });

  const composer = document.getElementById("composer") as HTMLTextAreaElement | null;
  composer?.addEventListener("input", () => { state.input = composer.value; });
  composer?.addEventListener("keydown", async (e) => {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      await sendPrompt();
    } else if (e.key === "Tab" && !state.input) {
      e.preventDefault();
      await toggleMode();
    }
  });
  document.getElementById("btn-send")?.addEventListener("click", () => { void sendPrompt(); });
  document.getElementById("btn-stop")?.addEventListener("click", async () => {
    if (state.active) await api.abort(state.active.id);
    state.busy = false;
    render();
  });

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

  document.getElementById("btn-modal-cancel")?.addEventListener("click", () => { state.modal = "none"; render(); });
  document.getElementById("modal-close")?.addEventListener("click", (e) => {
    if (e.target === e.currentTarget) { state.modal = "none"; render(); }
  });
  document.getElementById("modal-query")?.addEventListener("input", (e) => {
    state.modalQuery = (e.target as HTMLInputElement).value;
    render();
    const q = document.getElementById("modal-query") as HTMLInputElement | null;
    q?.focus(); q?.setSelectionRange(q.value.length, q.value.length);
  });
  document.querySelectorAll<HTMLButtonElement>("[data-cmd]").forEach((el) => {
    el.addEventListener("click", async () => {
      const cmd = el.dataset.cmd!;
      state.modal = "none";
      if (cmd === "new") await newSession();
      if (cmd === "mode") await toggleMode();
      if (cmd === "models") { state.models = (await api.models().catch(() => ({ models: [] }))).models.map((x) => x.id); state.modal = "models"; state.modalQuery = ""; }
      if (cmd === "files") { state.files = await api.files().catch(() => []); state.modal = "files"; state.modalQuery = ""; }
      if (cmd === "theme") state.theme = state.theme === "dark" ? "light" : "dark";
      if (cmd === "settings") { state.config = await api.config().catch(() => null); state.devices = await api.devices().catch(() => []); state.modal = "settings"; }
      if (cmd === "delete" && state.active) { await api.deleteSession(state.active.id); state.sessions = await api.sessions(); state.active = state.sessions[0] ?? null; }
      render();
    });
  });
  document.querySelectorAll<HTMLButtonElement>("[data-model]").forEach((el) => {
    el.addEventListener("click", async () => {
      const model = el.dataset.model!;
      await selectModel(model);
    });
  });
  document.getElementById("btn-save-model")?.addEventListener("click", async () => {
    if (state.modalQuery.trim()) await selectModel(state.modalQuery.trim());
  });
  document.querySelectorAll<HTMLButtonElement>("[data-file]").forEach((el) => {
    el.addEventListener("click", () => {
      const f = el.dataset.file!;
      if (!state.attachments.includes(f)) state.attachments.push(f);
      state.modal = "none"; render();
    });
  });
  document.getElementById("btn-pair-start")?.addEventListener("click", async () => {
    const p = await api.pairStart();
    state.pairInfo = p;
    render();
  });
  document.querySelectorAll<HTMLButtonElement>("[data-revoke]").forEach((el) => {
    el.addEventListener("click", async () => {
      await api.revokeDevice(el.dataset.revoke!);
      state.devices = await api.devices();
      render();
    });
  });
  document.getElementById("btn-save-settings")?.addEventListener("click", async () => {
    const api_base = (document.getElementById("cfg-api-base") as HTMLInputElement).value.trim();
    const model = (document.getElementById("cfg-model") as HTMLInputElement).value.trim();
    const api_key = (document.getElementById("cfg-api-key") as HTMLInputElement).value;
    const body: Record<string, string> = {};
    if (api_base) body.api_base = api_base;
    if (model) { body.model = model; state.model = model; }
    if (api_key) body.api_key = api_key;
    state.config = await api.updateConfig(body);
    state.modal = "none";
    render();
  });
}

async function newSession() {
  const s = await api.createSession(state.mode);
  state.sessions.unshift(s);
  state.active = s;
  state.streamingText = "";
  state.streamingReasoning = "";
  state.liveTools.clear();
  state.error = "";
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

async function sendPrompt() {
  const text = state.input.trim();
  if (!text) return;
  try {
    state.error = "";
    if (!state.active) await newSession();
    const sid = state.active!.id;
    state.input = "";
    const attachments = [...state.attachments];
    state.attachments = [];
    state.busy = true;
    await api.sendMessage(sid, text, attachments, state.mode);
    state.active = await api.getSession(sid);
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
        state.busy = true; state.streamingText += msg.delta; render();
      } else if (msg.type === "reasoning_delta" && msg.session_id === aid) {
        state.busy = true; state.streamingReasoning += msg.delta; render();
      } else if (msg.type === "tool_updated" && msg.session_id === aid) {
        state.liveTools.set(msg.tool_call_id, { id: msg.tool_call_id, name: msg.name, status: msg.status, output: msg.output, diff: msg.diff, duration_ms: msg.duration_ms });
        render();
      } else if (msg.type === "message_completed" && aid && msg.session_id === aid) {
        state.busy = false; state.streamingText = ""; state.streamingReasoning = ""; state.liveTools.clear();
        state.active = await api.getSession(aid);
        state.sessions = await api.sessions();
        render();
      } else if (msg.type === "approval_requested") {
        state.approvals.push(msg.approval); render();
      } else if (msg.type === "approval_resolved") {
        state.approvals = state.approvals.filter((a) => a.id !== msg.approval_id); render();
      } else if (msg.type === "error" && (!msg.session_id || msg.session_id === aid)) {
        state.busy = false; state.error = msg.message; render();
      }
    } catch { /* ignore malformed keepalive */ }
  };
  es.onerror = () => { setTimeout(() => { es.close(); connectEvents(); }, 2000); };
}

window.addEventListener("keydown", (e) => {
  if ((e.ctrlKey || e.metaKey) && (e.key.toLowerCase() === "k" || e.key.toLowerCase() === "p")) {
    e.preventDefault(); state.modal = "palette"; state.modalQuery = ""; render();
  } else if (e.key === "Escape") {
    if (state.modal !== "none") { state.modal = "none"; render(); }
    else if (state.approvals[0]) {
      const a = state.approvals[0];
      void api.decideApproval(a.id, false, a.args_sha256);
      state.approvals.shift(); render();
    }
  }
});

async function boot() {
  render();
  try {
    const h = await api.health();
    state.projectRoot = h.project_root;
    state.model = h.active_model;
    state.sessions = await api.sessions();
    state.active = state.sessions[0] ?? null;
    if (state.active) state.mode = state.active.agent_mode;
    state.telemetry = await api.telemetry().catch(() => null);
    state.approvals = await api.approvals().catch(() => []);
    connectEvents();
    setInterval(async () => {
      state.telemetry = await api.telemetry().catch(() => state.telemetry);
      if (!state.busy && state.modal === "none" && document.activeElement?.tagName !== "INPUT" && document.activeElement?.tagName !== "TEXTAREA") {
        render();
      }
    }, 5000);
  } catch (err) {
    state.error = `Cannot reach ditchd: ${err}`;
  }
  render();
}

void boot();
