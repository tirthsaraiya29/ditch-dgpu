import { esc } from "./state";

export function renderDiffWithLines(diff: string): string {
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

const MAX_CODE_LINES = 600;

export function renderCodeWithLines(content: string): string {
  const lines = content.split("\n");
  const shown = lines
    .slice(0, MAX_CODE_LINES)
    .map((line, i) => `<div class="diff-line"><span class="diff-ln">${i + 1}</span><span>${esc(line)}</span></div>`)
    .join("");
  if (lines.length > MAX_CODE_LINES) {
    return `${shown}<div class="diff-line" style="color:var(--text-muted);font-style:italic;"><span class="diff-ln">…</span><span>Truncated: showing first ${MAX_CODE_LINES} of ${lines.length} lines</span></div>`;
  }
  return shown;
}

export function inlineMd(s: string): string {
  const codeSpans: string[] = [];
  const withPlaceholders = s.replace(/`([^`]+)`/g, (_m, code: string) => {
    const idx = codeSpans.push(`<code>${esc(code)}</code>`) - 1;
    return `\u0000CODE${idx}\u0000`;
  });
  return esc(withPlaceholders)
    .replace(/\[([^\]]+)\]\((https?:\/\/[^\s)]+)\)/g, (_m, label: string, url: string) => {
      return `<a href="${url}" target="_blank" rel="noopener noreferrer">${label}</a>`;
    })
    .replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>")
    .replace(/(^|[^*])\*([^*]+)\*(?!\*)/g, "$1<em>$2</em>")
    .replace(/\u0000CODE(\d+)\u0000/g, (_m, idx: string) => codeSpans[Number(idx)] ?? "");
}

export function renderMarkdown(text: string): string {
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
