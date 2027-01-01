import { Rsx } from "../instruments/Rsx";
import { useRef, useState } from "react";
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
  const [caret, setCaret] = useState(0);
  const [scroll, setScroll] = useState(0);

  function position(field: HTMLTextAreaElement)
  {
    setCaret(field.selectionDirection === "backward" ? field.selectionStart : field.selectionEnd);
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

  return <Rsx view="PythonScriptEditor" snapshot={{ python, busy, filename, dirty, font, value, caret, scroll }}
    send={() => insert("# Hide from here\n", true)} slots={{ editor:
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
    }} />;
}
