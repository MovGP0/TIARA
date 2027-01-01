import { useId, useRef, useState } from "react";
import { Rsx } from "../instruments/Rsx";
import * as bridge from "../bridge";
import { trapFocus, useModal } from "../shared/modal";
import type { SpiceExportInfo, SpiceExportOptions } from "./types";
import "./spice-export.css";

export function SpiceExportDialog({ initial, onClose }: { initial: SpiceExportInfo; onClose: () => void })
{
  const ref = useModal("select");
  const title = useId();
  const running = useRef(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [status, setStatus] = useState("");
  async function run(action: () => Promise<void>)
  {
    if (running.current) { return; }
    running.current = true; setBusy(true); setError(""); setStatus("");
    try { await action(); }
    catch (reason) { setStatus(""); setError(String(reason)); }
    finally { running.current = false; setBusy(false); }
  }
  const close = () => run(async () => { await bridge.closeSpiceExport(initial.session); onClose(); });
  return <dialog ref={ref} className="workbench-dialog spice-export-dialog" aria-labelledby={title} aria-modal="true" tabIndex={-1}
    onCancel={(event) => { event.preventDefault(); event.stopPropagation(); void close(); }}
    onKeyDown={(event) =>
    {
      event.stopPropagation(); trapFocus(event, ref.current!);
      if (event.key === "F5" || ((event.ctrlKey || event.metaKey) && ["n", "o", "s", "p"].includes(event.key.toLowerCase()))) { event.preventDefault(); }
    }}>
    <Rsx<"close" | { export: SpiceExportOptions }> view="SpiceExportForm" snapshot={{ title, initial, busy, error, status }}
      send={command => {
        if (command === "close") { void close(); return; }
        void run(async () => {
          setStatus("Choose an export file…");
          const path = await bridge.exportSpice(initial.session, command.export, caption => setStatus(caption ?? "Finishing export…"));
          setStatus(path ? `Exported netlist: ${path}` : "Export cancelled.");
        });
      }} />
  </dialog>;
}
