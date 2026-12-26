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

export function renderCodeWithLines(content: string): string {
  return content
    .split("\n")
    .slice(0, 600)
    .map((line, i) => `<div class="diff-line"><span class="diff-ln">${i + 1}</span><span>${esc(line)}</span></div>`)
    .join("");
}

export function inlineMd(s: string): string {
  return esc(s)
    .replace(/`([^`]+)`/g, "<code>$1</code>")
    .replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>");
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
