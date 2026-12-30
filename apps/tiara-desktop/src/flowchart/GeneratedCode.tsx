import { useLayoutEffect, useMemo, useRef, useState } from "react";
import type { ReactNode } from "react";
import { editorFont } from "../python-shell/EditorSettings";
import type { FlowView } from "./bridge";
import "../shared/source-code.css";

type Format = "asm" | "lst" | "hex";

function lineTokens(line: string, format: Format) {
  if (format === "hex" && /^:[\da-f]{10,}$/i.test(line)) {
    return <><span data-token="keyword">{line.slice(0, 3)}</span><span data-token="type">{line.slice(3, 7)}</span>
      <span data-token="operator">{line.slice(7, 9)}</span>{line.slice(9, -2)}
      <span data-token="number">{line.slice(-2)}</span></>;
  }
  const spans: ReactNode[] = [];
  const tokens = /;.*|\b(?:fc|wait)_\d+:?|\b(?:LIST|__CONFIG|ORG|END|EQU|#include)\b|\b(?:[A-F\d]{4}|0X[\dA-F]+|\d+)\b|\b[A-Z]+\b/gi;
  let start = 0;
  for (const token of line.matchAll(tokens)) {
    const text = token[0];
    const kind = text.startsWith(";") ? "comment" : /^(?:fc|wait)_/.test(text) ? "type"
      : /^\d/.test(text) || (format === "lst" && token.index < 10 && /^[\da-f]{4}$/i.test(text)) ? "number" : "keyword";
    spans.push(line.slice(start, token.index), <span key={token.index} data-token={kind}>{text}</span>);
    start = token.index + text.length;
  }
  spans.push(line.slice(start));
  return spans;
}

interface Props {
  view: FlowView;
  block?: number;
  disabled: boolean;
  onExport: (format: Format) => void;
}

export function GeneratedCode({ view, block, disabled, onExport }: Props) {
  const [format, setFormat] = useState<Format>("asm");
  const [font] = useState(editorFont);
  const code = useRef<HTMLPreElement>(null);
  const text = view.generated?.[format];
  const lines = useMemo(() => text?.replace(/\r\n?/g, "\n").split("\n").map(line => ({
    id: /^(?:[\da-f]{4}\s+)?fc_(\d+):/i.exec(line)?.[1],
    body: lineTokens(line, format),
  })), [text, format]);
  useLayoutEffect(() => {
    const pane = code.current;
    const label = pane?.querySelector<HTMLElement>("[data-current]");
    if (pane && label) {
      const row = label.offsetTop;
      if (row < pane.scrollTop || row + label.offsetHeight > pane.scrollTop + pane.clientHeight) {
        pane.scrollTop = row - pane.clientHeight / 5;
      }
    }
  }, [block, lines]);
  return <section className="fc-code" aria-label="Generated code">
    <div className="fc-code-tools">
      <div className="fc-segment" role="group" aria-label="Output format">
        {(["asm", "lst", "hex"] as const).map(f => <button key={f} type="button" aria-pressed={f === format}
          onClick={() => setFormat(f)}>{f.toUpperCase()}</button>)}
      </div>
      <button type="button" className="fc-primary" onClick={() => onExport(format)} disabled={disabled || !text}>
        Export {format.toUpperCase()}…</button>
    </div>
    {lines ? <pre ref={code} key={format} tabIndex={0} data-language={format} aria-label={format.toUpperCase() + " output"}
      style={{ fontFamily: font.family, fontSize: font.size, fontWeight: font.bold ? "bold" : "normal", fontStyle: font.italic ? "italic" : "normal" }}>
      {lines.map(({ id, body }, i) => <span className="fc-line" key={i} data-current={id && Number(id) === block || undefined}>
        {body}{i < lines.length - 1 ? "\n" : null}</span>)}
    </pre> : <p className="fc-no-code">{view.problem || "No generated code is available for this chart."}</p>}
  </section>;
}
