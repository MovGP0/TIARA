import { useId, useRef, useState } from "react";
import { Dialog } from "../shared/Dialog";
import type { ConverterAction, ConverterFilters, ConverterInfo, ConverterReply } from "./types";

interface Props
{
  initial: ConverterInfo;
  onAction: (action: ConverterAction) => Promise<ConverterReply>;
  onClose: () => void;
}

const topologies: [ConverterFilters["topology"], string][] = [["buck", "Buck"], ["boost", "Boost"], ["buckBoost", "Buck-Boost"], ["inverting", "Inverting"]];
const fields = ["Min Input Voltage", "Max Input Voltage", "Output Voltage", "Max Output Current", "Min Frequency", "Max Frequency"];

export function ConvertersDialog({ initial, onAction, onClose }: Props)
{
  const id = useId();
  const [info, setInfo] = useState(initial);
  const [filters, setFilters] = useState(() => structuredClone(initial.filters));
  const [error, setError] = useState(initial.error ?? "");
  const [busy, setBusy] = useState(false);
  const running = useRef(false);
  async function act(action: ConverterAction)
  {
    if (running.current) { return; }
    running.current = true; setBusy(true); setError("");
    try
    {
      const reply = await onAction(action);
      if (!reply.info) { onClose(); return; }
      setInfo(reply.info); setFilters(reply.info.filters); setError(reply.info.error ?? reply.notice ?? "");
    }
    catch (reason) { setError(String(reason)); }
    finally { running.current = false; setBusy(false); }
  }
  function change(update: Partial<ConverterFilters>) { setFilters((current) => ({ ...current, ...update })); setError(""); }
  function value(index: number, text: string)
  {
    setFilters((current) => { const values = [...current.values] as ConverterFilters["values"]; values[index] = text; return { ...current, values }; }); setError("");
  }
  const choosing = info.missingExample !== null;
  return <Dialog title="Converters" className="converters-dialog" busy={busy} error={error} showHelp={false} helpAvailable={false}
    submitLabel={choosing ? "Yes" : "Open"} initialFocus="select"
    onSubmit={() => { void act(choosing ? { type: "missingDecision", context: info.context, download: true } : { type: "openSelected", context: info.context, filters }); }}
    onCancel={() => { void act({ type: "cancel", context: info.context, filters }); }}
    actions={choosing ? <button type="button" disabled={busy} onClick={() => { void act({ type: "missingDecision", context: info.context, download: false }); }}>No</button>
      : <button type="button" disabled={busy} onClick={() => { void act({ type: "search", context: info.context, filters }); }}>Search</button>}>
    <fieldset className="converter-filters" disabled={choosing}>
      <label className="dialog-field">Manufacturer<select value={filters.manufacturer} onChange={(event) => change({ manufacturer: event.target.value })}>
        {info.manufacturers.map((name) => <option key={name} value={name}>{name}</option>)}
      </select></label>
      <label className="dialog-field">Topology<select value={filters.topology} onChange={(event) => change({ topology: event.target.value as ConverterFilters["topology"] })}>
        {topologies.map(([kind, label]) => <option key={kind} value={kind}>{label}</option>)}
      </select></label>
      {fields.map((caption, index) => <label className="dialog-field" key={caption} htmlFor={`${id}-${index}`}>{caption}
        <input id={`${id}-${index}`} value={filters.values[index]} onChange={(event) => value(index, event.target.value)} /></label>)}
      <label><input type="checkbox" checked={filters.automotive} onChange={(event) => change({ automotive: event.target.checked })} />Automotive</label>
      <label><input type="checkbox" checked={filters.pmbus} onChange={(event) => change({ pmbus: event.target.checked })} />PMBus</label>
    </fieldset>
    {choosing && <p className="converter-question" role="status">Example “{info.missingExample}” is missing. Open the converter add-on download in your browser? The add-on is not installed automatically.</p>}
    <div className="converter-results"><table aria-label="Converters"><thead><tr>{["Manufacturer", "Name", "Topology", "Vin", "Vout", "Iout", "Frequency"].map((caption) => <th scope="col" key={caption}>{caption}</th>)}</tr></thead>
      <tbody>{info.rows.map((row, index) => <tr key={`${row.manufacturer}-${row.name}-${index}`} className={index === info.selectedRow ? "selected" : undefined}>
        <td>{row.manufacturer}</td><td><button type="button" aria-pressed={index === info.selectedRow} disabled={choosing || busy} onClick={() => { void act({ type: "select", context: info.context, filters, row: index }); }}>{row.name}</button></td>
        <td>{topologies.find(([kind]) => row.topology === kind)?.[1] ?? row.topology}</td><td>{row.inputVoltage}</td><td>{row.outputVoltage}</td><td>{row.outputCurrent}</td><td>{row.frequency}</td>
      </tr>)}</tbody></table></div>
    <p className="dialog-hint" role="status">{info.status}{info.rows.length === 0 && !info.error ? " — No matching converters." : ""}</p>
  </Dialog>;
}
