import { useMemo, useRef, useState } from "react";
import { SourceEditor } from "../shared/SourceCode";
import type { Language } from "../shared/syntax";
import type { ScriptFont } from "./types";

interface Props {
  language?: Language;
  value: string;
  busy: boolean;
  font: ScriptFont;
  filename: string;
  dirty: boolean;
  onChange: (value: string) => void;
}

const labels = { python: "Python source", vhdl: "VHDL source", verilog: "Verilog source", spice: "SPICE source" };

export function ScriptEditor({ language, value, busy, font, filename, dirty, onChange }: Props)
{
  const python = language === "python";
  const area = useRef<HTMLTextAreaElement>(null);
  const [caret, setCaret] = useState({ line: 1, col: 1 });
  const [scroll, setScroll] = useState(0);
  const lines = useMemo(() => {
    let count = 1;
    for (const char of value) { if (char === "\n") { count++; } }
    return count;
  }, [value]);
  const height = font.size * 1.5;
  const first = Math.floor(scroll / height);
  // Paint just the visible line numbers, even for large CSV files.
  const numbers = Array.from({ length: Math.min(120, lines - first) }, (_, index) => first + index + 1);

  function position(field: HTMLTextAreaElement)
  {
    const end = field.selectionDirection === "backward" ? field.selectionStart : field.selectionEnd;
    const prefix = field.value.slice(0, end);
    const line = 1 + (prefix.match(/\n/g)?.length ?? 0);
    setCaret({ line, col: Array.from(prefix.slice(prefix.lastIndexOf("\n") + 1)).length + 1 });
  }

  function insert(text: string, marker = false)
  {
    const field = area.current!;
    field.focus();
    if (marker) {
      const start = field.value.slice(0, field.selectionStart).lastIndexOf("\n") + 1;
      field.setSelectionRange(start, start);
    }
    // Use the browser's undo stack where available.
    if (!document.execCommand("insertText", false, text)) {
      field.setRangeText(text, field.selectionStart, field.selectionEnd, "end");
      onChange(field.value);
    }
    position(field);
  }

  return <>
    <div className="py-controls py-style">
      <div className="py-filename" title={filename}>{filename}{dirty && <span> · Modified</span>}</div>
      {python && <button type="button" disabled={busy} title="Insert # Hide from here above the current line"
        onClick={() => insert("# Hide from here\n", true)}>Hide marker</button>}
      <span className="py-caret">Line {caret.line} · Col {caret.col}</span>
    </div>
    <div className="py-code" style={{ fontFamily: font.family + ", monospace", fontSize: font.size, lineHeight: 1.5,
      fontWeight: font.bold ? "bold" : "normal", fontStyle: font.italic ? "italic" : "normal" }}>
      <div aria-hidden="true" className="py-gutter" style={{ width: String(lines).length + 2 + "ch" }}>
        <div style={{ transform: "translateY(" + (first * height - scroll) + "px)" }}>
          {numbers.map(n => <div key={n} style={{ color: n === caret.line ? "var(--accent-bright)" : undefined }}>{n}</div>)}
        </div>
      </div>
      <SourceEditor ref={area} language={language} value={value}
        aria-label={language ? labels[language] : "CSV input"} readOnly={busy} wrap="off" spellCheck={false}
        onScroll={event => setScroll(event.currentTarget.scrollTop)}
        onSelect={event => position(event.currentTarget)}
        onChange={event => { onChange(event.target.value); position(event.target); }}
        onKeyDown={event => {
          if (busy || !language || event.nativeEvent.isComposing || event.shiftKey || event.ctrlKey || event.metaKey || event.altKey) { return; }
          if (event.key === "Enter") {
            const field = event.currentTarget;
            const prefix = field.value.slice(0, field.selectionStart);
            const line = prefix.slice(prefix.lastIndexOf("\n") + 1);
            const indent = line.match(/^[ \t]*/)?.[0] ?? "";
            event.preventDefault();
            insert("\n" + indent + (python && line.trimEnd().endsWith(":") ? "    " : ""));
            return;
          }
          if (event.key !== "Tab") { return; }
          event.preventDefault();
          event.stopPropagation();
          insert("    ");
        }} />
    </div>
  </>;
}
