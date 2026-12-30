import { useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { editorFont } from "../python-shell/EditorSettings";
import { tokens, type FabricationLanguage } from "../shared/syntax";
import "../shared/source-code.css";
import "./source-text.css";

interface Props
{
  text: string;
  language: FabricationLanguage;
  readOnly: boolean;
  onChange: (text: string) => void;
  name: string;
}

// Index offsets instead of allocating one string and a set of DOM nodes per line.
function lineStarts(text: string)
{
  let count = 1;
  for (let i = text.indexOf("\n"); i !== -1; i = text.indexOf("\n", i + 1)) { count++; }
  const starts = new Uint32Array(count);
  for (let i = 1; i < count; i++) { starts[i] = text.indexOf("\n", starts[i - 1]) + 1; }
  return starts;
}

function lineAt(starts: Uint32Array, offset: number)
{
  let low = 0, high = starts.length;
  while (low + 1 < high)
  {
    const mid = Math.floor((low + high) / 2);
    if (starts[mid] <= offset) { low = mid; }
    else { high = mid; }
  }
  return low;
}

const block = 16;
const maxInk = 64 * 1024;

export function SourceText({ text, language, readOnly, onChange, name }: Props)
{
  const area = useRef<HTMLTextAreaElement>(null);
  const [font] = useState(editorFont);
  const height = Math.round(font.size * 1.5);
  const [caret, setCaret] = useState(0);
  const [viewport, setViewport] = useState({ top: 0, left: 0, width: 0, height: 0 });
  // Browser textarea offsets always count a line break as one character.
  const value = useMemo(() => text.replace(/\r\n?/g, "\n"), [text]);
  const starts = useMemo(() => lineStarts(value), [value]);
  const row = lineAt(starts, caret);
  const col = caret - starts[row] + 1;

  function position(field: HTMLTextAreaElement)
  {
    setCaret(field.selectionDirection === "backward" ? field.selectionStart : field.selectionEnd);
  }
  function align()
  {
    const field = area.current!;
    const top = field.scrollTop, left = field.scrollLeft, width = field.clientWidth, height = field.clientHeight;
    setViewport(last => last.top === top && last.left === left && last.width === width && last.height === height
      ? last : { top, left, width, height });
  }
  useLayoutEffect(() =>
  {
    const observer = new ResizeObserver(align);
    observer.observe(area.current!);
    return () => observer.disconnect();
  }, []);
  useLayoutEffect(() => { position(area.current!); align(); }, [value]);

  // Scroll a block at a time so a single wheel notch usually only moves the overlay.
  const first = Math.max(0, Math.floor(viewport.top / height / block) * block - 1);
  const end = Math.min(starts.length, first + Math.ceil(viewport.height / height) + block + 2);
  const offset = first * height - viewport.top;
  const ink = useMemo(() =>
  {
    const from = starts[first] ?? value.length;
    const to = starts[end] ?? value.length;
    // Very long single lines (e.g. minified job files) remain fully editable with native ink.
    if (to - from > maxInk) { return null; }
    const nodes: ReactNode[] = [];
    for (const { kind, value: token } of tokens(language, value.slice(from, to)))
    {
      if (nodes.length === 4096) { return null; }
      nodes.push(kind ? <span key={nodes.length} data-token={kind}>{token}</span> : token);
    }
    return nodes;
  }, [value, language, starts, first, end]);

  return <div className="fabrication-source">
    <div className="fabrication-code" style={{ fontFamily: font.family + ", monospace", fontSize: font.size,
      lineHeight: height + "px", fontWeight: font.bold ? "bold" : "normal", fontStyle: font.italic ? "italic" : "normal" }}>
      <div className="fabrication-lines" aria-hidden="true" style={{ width: String(starts.length).length + 2 + "ch" }}>
        <div style={{ transform: `translateY(${offset}px)` }}>
          {Array.from({ length: end - first }, (_, i) =>
            <div key={i + first} data-current={i + first === row || undefined}>{i + first + 1}</div>)}
        </div>
      </div>
      <div className="fabrication-body">
        <textarea ref={area} aria-label={`Source of ${name}`} value={value} readOnly={readOnly}
          wrap="off" autoCorrect="off" autoCapitalize="off" autoComplete="off" spellCheck={false}
          onScroll={align} onSelect={event => position(event.currentTarget)}
          onChange={event => onChange(event.currentTarget.value)} />
        {ink && <div className="fabrication-ink" aria-hidden="true" style={{ width: viewport.width, height: viewport.height }}>
          <pre data-language={language} style={{ transform: `translate(${-viewport.left}px, ${offset}px)` }}>{ink}</pre>
        </div>}
      </div>
    </div>
    <div className="fabrication-position">Line {row + 1} · Col {col}</div>
  </div>;
}
