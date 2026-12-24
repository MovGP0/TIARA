import { useState } from "react";
import { Dialog } from "../shared/Dialog";
import { GateTables, type GatePreview } from "./GateTables";
import "./proteus.css";

interface Device
{
  reference: string;
  device: string;
  value: string;
  model: string | null;
  issue: string | null;
  pins: { name: string; number: string; net: number | null }[];
}

export interface Report
{
  session: string;
  name: string;
  sheet: string;
  version: number;
  issues: string[];
  devices: Device[];
  nets: string[];
  gates: GatePreview[];
}

interface Props
{
  report: Report;
  onClose: () => void;
  onConvert: () => Promise<void>;
}

export function Proteus({ report, onClose, onConvert }: Props)
{
  const [query, setQuery] = useState("");
  const [net, setNet] = useState<number | null>(null);
  const [unresolved, setUnresolved] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const missing = report.devices.filter(item => item.issue).length;
  const blocked = missing > 0 || report.issues.length > 0;
  const netName = (index: number) => "#" + (index + 1) + " · " + (report.nets[index] || "Unnamed");
  const matches = report.devices.filter(item =>
    (!unresolved || item.issue) && (net === null || item.pins.some(pin => pin.net === net)) &&
    [item.reference, item.device, item.value].some(text => text.toLowerCase().includes(query.trim().toLowerCase())));

  function trace(index: number | null)
  {
    setNet(net === index ? null : index);
    setQuery("");
    setUnresolved(false);
  }

  async function convert()
  {
    setError(""); setBusy(true);
    try { await onConvert(); }
    catch (reason) { setError(String(reason)); setBusy(false); }
  }

  return <Dialog title="Import Proteus project" className="proteus-import" busy={busy} error={error}
    showHelp={false} helpAvailable={false} submitLabel="Open as TSC" submitDisabled={blocked}
    onCancel={onClose} onSubmit={() => void convert()} initialFocus='input[type="search"]'
    onKeyDown={event => { if (event.key === "Enter" && event.target instanceof HTMLInputElement) { event.preventDefault(); } }}>
    <div className="proteus-file"><strong>{report.name}</strong>
      <span>{report.sheet} · File version {report.version} · {report.nets.length} {report.nets.length === 1 ? "net" : "nets"}</span></div>
    {report.gates.length > 0 && <GateTables gates={report.gates} devices={report.devices} trace={trace} />}
    <div className="proteus-filters">
      <input type="search" aria-label="Find device" placeholder="Reference, device or value" value={query} onChange={event => setQuery(event.target.value)} />
      <select aria-label="Trace net" value={net ?? ""} onChange={event => setNet(event.target.value === "" ? null : Number(event.target.value))}>
        <option value="">All nets</option>
        {report.nets.map((_, i) => <option key={i} value={i}>{netName(i)}</option>)}
      </select>
      <label><input type="checkbox" checked={unresolved} disabled={!missing} onChange={e => setUnresolved(e.target.checked)} /> Unresolved ({missing})</label>
    </div>
    <div className="proteus-table"><table aria-label="Proteus connections">
      <thead><tr><th>Reference</th><th>Device</th><th>Value</th><th>Pin → net</th><th>Native model</th></tr></thead>
      <tbody>{matches.map((item, index) => <tr key={index}>
        <th scope="row">{item.reference || "—"}</th><td>{item.device}</td><td>{item.value || "—"}</td>
        <td>{item.pins.map((pin, i) => <div key={i}>
          <span>{pin.name || "Pin " + (i + 1)}{pin.number && pin.number !== pin.name ? " (" + pin.number + ")" : ""}</span>
          {pin.net === null ? <small>Unconnected</small> :
            <button type="button" aria-pressed={net === pin.net} onClick={() => trace(pin.net)}>{netName(pin.net)}</button>}
        </div>)}</td>
        <td>{item.issue ? <span className="proteus-gap">{item.issue}</span> : item.model}</td>
      </tr>)}</tbody>
    </table>{!matches.length && <p>No matching devices</p>}</div>
    {report.issues.map(issue => <div className="proteus-gap" key={issue}>{issue}</div>)}
    {report.gates.length > 0 && !blocked && <p>Opens a new TSC with 5 V high/low switches, TTL gates and logic indicators.
      Edit a switch in Properties to save its level. Digital Step-by-Step changes are temporary. Timing uses the TIARA gate models.</p>}
    {report.gates.length === 0 && <p>{blocked ? "Resolve the listed issues in Proteus and reopen the project to convert it." :
      "Opens a new, editable circuit using stock symbols and automatic wiring. The original layout, artwork and firmware stay in the Proteus file."}</p>}
  </Dialog>;
}
