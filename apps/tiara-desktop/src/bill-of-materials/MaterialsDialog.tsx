import { useId, useRef, useState } from "react";
import * as bridge from "../bridge";
import { trapFocus, useModal } from "../shared/modal";
import { materialFields, materialOrder, parameterHeadings } from "./types";
import type { MaterialsReport } from "./types";
import "./materials.css";

export function MaterialsDialog({ initial, onClose }: { initial: MaterialsReport; onClose: () => void })
{
  const ref = useModal("[data-materials-create]");
  const title = useId();
  const [report, setReport] = useState(initial);
  const captions = [...materialFields.slice(0, 3), ...parameterHeadings(report.bomHeadings)];
  const [settings, setSettings] = useState(() => structuredClone(initial.settings));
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
    <header><h2 id={title}>Bill of Materials</h2><button type="button" disabled={busy} aria-label="Close Bill of Materials" onClick={() => void close()}>×</button></header>
    <p className="bom-source">{report.sourceName}</p>
    <div className="bom-layout">
      <fieldset disabled={busy} className="bom-settings">
        <legend>Report settings</legend>
        <label><input type="checkbox" checked={settings.singleComponentPerLine} onChange={(event) => setSettings({ ...settings, singleComponentPerLine: event.target.checked })} />Single component per line</label>
        <label><input type="checkbox" checked={settings.eliminateExtraCommas} onChange={(event) => setSettings({ ...settings, eliminateExtraCommas: event.target.checked })} />Eliminate extra commas</label>
        <fieldset><legend>Include in Report</legend>
          {materialOrder.map((field, index) => <label key={field}><input type="checkbox" checked={settings.includedFields[index]}
            onChange={(event) => setSettings({ ...settings, includedFields: settings.includedFields.map((included, at) => at === index ? event.target.checked : included) })} />{captions[index]}</label>)}
        </fieldset>
        <label>Group and Order By<select value={settings.orderBy} onChange={(event) => setSettings({ ...settings, orderBy: event.target.value as typeof settings.orderBy })}>
          {materialOrder.map((field, index) => <option key={field} value={field}>{captions[index]}</option>)}
        </select></label>
      </fieldset>
      <section className="bom-report" aria-label="Generated Bill of Materials">
        <table><thead><tr>{report.grid.headers.map((heading, index) => <th key={index} scope="col">{heading}</th>)}</tr></thead>
          <tbody>{report.grid.rows.length ? report.grid.rows.map((row, index) => <tr key={`${report.revision}:${index}`}>{row.map((cell, column) => <td key={column}>{cell}</td>)}</tr>)
            : <tr><td colSpan={report.grid.headers.length}>{report.error ? "No report generated." : "No material components in this scope."}</td></tr>}</tbody>
        </table>
      </section>
    </div>
    {(error || report.error) && <p className="dialog-error bom-message" role="alert">{error || report.error}</p>}
    {status && <p className="bom-message" role="status">{status}</p>}
    <footer className="bom-actions">
      <button type="button" data-materials-create disabled={busy} className="primary" onClick={() => void run(async () => setReport(await bridge.createMaterials(report.session, settings)))}>Create</button>
      <button type="button" disabled={busy || !report.canExport} onClick={() => void run(async () =>
      {
        await bridge.validateMaterialsPrint(report.session, report.revision); window.print();
      })}>Print...</button>
      <button type="button" disabled={busy || !report.canExport} onClick={() => void run(async () =>
      {
        const path = await bridge.exportMaterials(report.session, report.revision); if (path) { setStatus(`Saved report: ${path}`); }
      })}>Save...</button>
      <span className="toolbar-spacer" />
      <button type="button" disabled={busy || !report.helpAvailable} onClick={() => void run(bridge.materialsHelp)}>Help</button>
      <button type="button" disabled={busy} onClick={() => void close()}>Close</button>
    </footer>
  </dialog>;
}
