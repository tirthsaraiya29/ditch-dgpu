import { renderDiffWithLines, renderMarkdown } from "./markdown";
import { engineStatusLine, esc, state, statusClass } from "./state";

export function hwGridHtml(): string {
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

export function liveStreamInnerHtml(): string {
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

export function patchTelemetryDom() {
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

export function patchLiveStreamDom(onFallbackRender: () => void) {
  const tr = document.getElementById("transcript");
  if (!tr) {
    onFallbackRender();
    return;
  }
  const nearBottom = tr.scrollHeight - tr.scrollTop - tr.clientHeight < 80;
  let el = document.getElementById("live-stream-msg");
  if (!el) {
    const inner = tr.querySelector(".transcript-inner");
    if (!inner) {
      onFallbackRender();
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
