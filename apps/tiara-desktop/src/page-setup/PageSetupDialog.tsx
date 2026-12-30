import { useId, useRef, useState } from "react";
import * as bridge from "../bridge";
import { trapFocus, useModal } from "../shared/modal";
import type { MarginEdge, Orientation, PageChange, PageInfo, Paper } from "./types";
import { measurement, type MeasurementUnit } from "./measurements";
import "./page-setup.css";

interface Props
{
  initial: PageInfo;
  initialUnit: MeasurementUnit;
  onChange: (page: PageInfo) => void;
  onClose: () => void;
}

export function PageSetupDialog({ initial, initialUnit, onChange, onClose }: Props)
{
  // Keep the units of any outstanding edits stable if another window changes its settings.
  const [unit] = useState(initialUnit);
  const { input, display, suffix } = measurement(unit);
  const ref = useModal("select");
  const title = useId();
  const [info, setInfo] = useState(initial);
  const [paper, setPaper] = useState(initial.setup.paper);
  const [orientation, setOrientation] = useState(initial.setup.orientation);
  const [margins, setMargins] = useState<Record<MarginEdge, string>>({
    left: input(initial.setup.margins.left), top: input(initial.setup.margins.top),
    right: input(initial.setup.margins.right), bottom: input(initial.setup.margins.bottom),
  });
  const queue = useRef(Promise.resolve());
  const [pending, setPending] = useState(0);
  const [closing, setClosing] = useState(false);
  const [error, setError] = useState("");
  const [marginErrors, setMarginErrors] = useState<Partial<Record<MarginEdge, string>>>({});
  function change(change: PageChange)
  {
    setPending((count) => count + 1);
    setError("");
    queue.current = queue.current.then(async () =>
    {
      const next = await bridge.changePageSetup(change);
      setInfo(next); onChange(next);
      if (change.type === "margin") { setMarginErrors((current) => ({ ...current, [change.edge]: undefined })); }
    }).catch((reason) =>
    {
      if (change.type === "margin") { setMarginErrors((current) => ({ ...current, [change.edge]: String(reason) })); }
      else { setError(String(reason)); }
    }).finally(() => setPending((count) => count - 1));
  }
  async function close()
  {
    if (closing) { return; }
    setClosing(true);
    await queue.current;
    onClose();
  }
  return <dialog ref={ref} className="workbench-dialog page-setup-dialog" aria-labelledby={title} aria-modal="true" tabIndex={-1}
    onCancel={(event) => { event.preventDefault(); event.stopPropagation(); void close(); }}
    onKeyDown={(event) =>
    {
      event.stopPropagation(); trapFocus(event, ref.current!);
      if (event.key === "F5" || ((event.ctrlKey || event.metaKey) && ["n", "o", "s"].includes(event.key.toLowerCase()))) { event.preventDefault(); }
    }}>
    <header><h2 id={title}>Page Setup</h2><button type="button" aria-label="Close Page Setup" disabled={closing} onClick={() => void close()}>×</button></header>
    <fieldset disabled={closing} className="dialog-fields">
      <label className="dialog-field">Paper<select value={paper} onChange={(event) =>
      {
        const value = event.target.value as Paper; setPaper(value); change({ type: "paper", value });
      }}>
        {initial.papers.map((choice) => <option key={choice.paper} value={choice.paper}>{choice.paper} ({display(choice.widthMm)} × {display(choice.heightMm)} {suffix})</option>)}
      </select></label>
      <label className="dialog-field">Orientation<select value={orientation} onChange={(event) =>
      {
        const value = event.target.value as Orientation; setOrientation(value); change({ type: "orientation", value });
      }}>
        {initial.orientations.map((value) => <option key={value} value={value}>{value}</option>)}
      </select></label>
      <p className="page-setup-caption">Margins ({suffix})</p>
      <div className="page-setup-margins">
        {(["left", "top", "right", "bottom"] as const).map((edge) => <label key={edge} className="dialog-field">
          {edge[0].toUpperCase() + edge.slice(1)}<input aria-label={`${edge[0].toUpperCase() + edge.slice(1)} margin (${suffix})`}
            aria-invalid={!!marginErrors[edge]}
            inputMode="decimal" maxLength={64} value={margins[edge]} onChange={(event) =>
            {
              const value = event.target.value;
              setMargins((current) => ({ ...current, [edge]: value })); change({ type: "margin", edge, value, unit });
            }} onBlur={() =>
            {
              const value = margins[edge].trim();
              if (value && Number.isFinite(Number(value)) && Number(value) < 0) { setMargins((current) => ({ ...current, [edge]: "0" })); }
            }} />
        </label>)}
      </div>
    </fieldset>
    <p className="page-setup-summary" role="status" aria-live="polite">{info.setup.paper} {info.setup.orientation.toLowerCase()} · {display(info.printableWidthMm)} × {display(info.printableHeightMm)} {suffix} to draw on</p>
    {pending > 0 && <p className="page-setup-caption" role="status">Applying page settings…</p>}
    {Object.entries(marginErrors).map(([edge, reason]) => reason && <p key={edge} className="dialog-error" role="alert">{edge[0].toUpperCase() + edge.slice(1)} margin: {reason}</p>)}
    {error && <p className="dialog-error" role="alert">{error}</p>}
    <footer><span className="toolbar-spacer" /><button type="button" disabled={closing} onClick={() => void close()}>Close</button></footer>
  </dialog>;
}
