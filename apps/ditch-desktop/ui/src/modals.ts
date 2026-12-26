import type { KvQuant, PendingApproval } from "./api";
import { LANGUAGE_OPTIONS, tr } from "./i18n";
import { renderDiffWithLines } from "./markdown";
import {
  DEFAULT_CONTEXT_LIMIT,
  esc,
  fmtBytes,
  fmtNum,
  MAX_CONTEXT_LIMIT,
  MIN_CONTEXT_LIMIT,
  residencyClass,
  residencyLabel,
  SHORTCUTS,
  state,
  type SettingsTab,
} from "./state";

export function renderApprovalModal(req: PendingApproval): string {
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

export function renderSettingsModal(): string {
  const p = state.prefs;
  const sw = (id: string, on: boolean, label: string) =>
    `<button type="button" class="switch ${on ? "on" : ""}" data-switch="${id}" role="switch" aria-checked="${on}" aria-label="${esc(label)}"></button>`;

  let heading = "General";
  let content = "";
  if (state.settingsTab === "general") {
    heading = tr(p.language, "general");
    content = `
      <div class="setting-row"><div><div class="setting-label">New layout</div><div class="setting-desc">Multi-tabbed session header and centered home canvas</div></div>${sw("newLayout", p.newLayout, "New layout")}</div>
      <div class="setting-row"><div><label class="setting-label" for="pref-language">${esc(tr(p.language, "language"))}</label><div class="setting-desc">Interface display language (partial)</div></div>
        <select class="pill-select" id="pref-language">${LANGUAGE_OPTIONS.map((lang) => `<option value="${esc(lang)}" ${p.language === lang ? "selected" : ""}>${esc(lang)}</option>`).join("")}</select>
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
        <label for="cfg-context-limit">Context limit (tokens, ${MIN_CONTEXT_LIMIT}–${MAX_CONTEXT_LIMIT})</label>
        <input id="cfg-context-limit" type="number" min="${MIN_CONTEXT_LIMIT}" max="${MAX_CONTEXT_LIMIT}" value="${state.config?.context_limit ?? DEFAULT_CONTEXT_LIMIT}" />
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

export function renderModelsModal(): string {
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
                      ${(m.shard_count ?? 1) > 1 ? `<span>${m.shard_count} shards${m.shard_incomplete ? " (incomplete)" : ""}</span>` : ""}
                      ${m.engine_supported === false ? `<span style="color:var(--warning);">probe only</span>` : ""}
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
              <div style="font-family:var(--font-mono);font-size:10.5px;color:var(--text-muted);word-break:break-all;margin-bottom:4px;">${esc(focusedModel.relative_path)}</div>
              <div class="model-meta-row"><span>Family</span><span>${esc(focusedModel.family || focusedModel.architecture)}</span></div>
              <div class="model-meta-row"><span>Quant</span><span>${esc(focusedModel.quant_summary || "--")}</span></div>
              <div class="model-meta-row"><span>Runtime</span><span>${focusedModel.engine_supported === false ? "Unsupported" : "Ready"}</span></div>
              ${focusedModel.unsupported_reason ? `<div class="state-msg err" style="padding:4px 0;font-size:11px;">${esc(focusedModel.unsupported_reason)}</div>` : ""}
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
              <button type="button" class="btn btn-primary" id="btn-activate-gguf" data-path="${esc(focusedModel.path)}" ${focusedModel.engine_supported === false ? `disabled title="${esc(focusedModel.unsupported_reason ?? "Unsupported by current ModelRunner")}"` : ""} style="margin-top:auto;">${focusedModel.engine_supported === false ? "Unsupported by runtime" : "Activate in harness"}</button>`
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

export function renderModal(): string {
  if (state.modal === "settings") return renderSettingsModal();

  if (state.modal === "palette") {
    const cmds = [
      { id: "new", label: "New session tab", hint: "Ctrl+N" },
      { id: "home", label: "Go to home canvas", hint: "" },
      { id: "terminal", label: "Toggle terminal drawer", hint: "/terminal" },
      { id: "compact", label: "Compact session context", hint: "/compact" },
      { id: "init", label: "Generate AGENTS.md", hint: "/init" },
      { id: "mode", label: "Switch Build / Plan mode", hint: "Tab" },
      { id: "models", label: "Select model", hint: "/model" },
      { id: "models_dir", label: "Select model folder", hint: "/models-dir" },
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

  if (state.modal === "models") return renderModelsModal();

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
