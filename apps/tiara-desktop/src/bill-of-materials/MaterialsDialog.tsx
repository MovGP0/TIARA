import { useId, useRef, useState } from "react";
import * as bridge from "../bridge";
import { trapFocus, useModal } from "../shared/modal";
import { Rsx } from "../instruments/Rsx";
import type { MaterialsReport, MaterialsSettings } from "./types";
import "./materials.css";

export function MaterialsDialog({ initial, onClose }: { initial: MaterialsReport; onClose: () => void })
{
  const ref = useModal("[data-materials-create]");
  const title = useId();
  const [report, setReport] = useState(initial);
  const [busy, setBusy] = useState(false);
  const running = useRef(false);
  const [error, setError] = useState("");
  const [status, setStatus] = useState("");
  async function run(action: () => Promise<void>)
  {
    if (running.current) { return; }
    running.current = true;
    setBusy(true); setError(""); setStatus("");
    try { await action(); }
    catch (reason) { setError(String(reason)); }
    finally { running.current = false; setBusy(false); }
  }
  const close = () => run(async () => { await bridge.closeMaterials(report.session); onClose(); });
  return <dialog ref={ref} className="workbench-dialog bom-dialog" aria-labelledby={title} aria-modal="true" tabIndex={-1}
    onCancel={(event) => { event.preventDefault(); event.stopPropagation(); void close(); }}
    onKeyDown={(event) =>
    {
      event.stopPropagation(); trapFocus(event, ref.current!);
      if (event.key === "F5" || ((event.ctrlKey || event.metaKey) && ["n", "o", "s", "p"].includes(event.key.toLowerCase()))) { event.preventDefault(); }
    }}>
    <Rsx<"close" | "print" | "save" | "help" | { create: MaterialsSettings }> view="MaterialsReportView"
      snapshot={{ title, report, busy, error, status }} send={command => {
        if (command === "close") { void close(); return; }
        void run(async () => {
          if (command === "help") { await bridge.materialsHelp(); }
          else if (command === "print") { await bridge.validateMaterialsPrint(report.session, report.revision); window.print(); }
          else if (command === "save") {
            const path = await bridge.exportMaterials(report.session, report.revision);
            if (path) { setStatus(`Saved report: ${path}`); }
          }
          else { setReport(await bridge.createMaterials(report.session, command.create)); }
        });
      }} />
  </dialog>;
}
