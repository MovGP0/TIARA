import { useId, useRef, useState } from "react";
import { Rsx } from "../instruments/Rsx";
import * as bridge from "../bridge";
import { trapFocus, useModal } from "../shared/modal";
import type { MarginEdge, PageChange, PageInfo } from "./types";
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
    <Rsx view="PageSetupDialog" send={(command: PageChange | { type: "close" }) => {
      if (command.type === "close") void close();
      else change(command);
    }} snapshot={{
      title, unit, suffix, pending, closing, marginErrors, error,
      paper: info.setup.paper, orientation: info.setup.orientation, orientations: initial.orientations,
      papers: initial.papers.map(item => [item.paper, display(item.widthMm), display(item.heightMm)]),
      margins: (["left", "top", "right", "bottom"] as const).map(edge => input(initial.setup.margins[edge])),
      printable: [display(info.printableWidthMm), display(info.printableHeightMm)],
    }} />
  </dialog>;
}
