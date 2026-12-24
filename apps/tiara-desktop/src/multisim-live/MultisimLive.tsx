import { useMemo, useState } from "react";
import { saveMultisimCopy } from "../bridge";
import { Dialog } from "../shared/Dialog";
import "./multisim-live.css";

interface Component
{
  guid: string;
  kind: string;
  reference: string;
  symbol: string;
  parameters: Record<string, string | null>;
  pins: { name: string; number: string; net: number | null }[];
}

export interface Report
{
  session: string;
  name: string;
  components: Component[];
  nets: string[];
  connectors: [string, string][];
}

export function MultisimLive({ report, onClose }: { report: Report; onClose: () => void })
{
  const [query, setQuery] = useState("");
  const [selected, setSelected] = useState(report.components[0]?.guid);
  const [net, setNet] = useState<number | null>(null);
  const [edits, setEdits] = useState(new Map<string, string>());
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [saved, setSaved] = useState("");
  const count = (n: number, label: string) => n + " " + label + (n === 1 ? "" : "s");
  const reference = (item: Component) => edits.get(item.guid) ?? item.reference;
  const netName = (index: number) => "#" + (index + 1) + " · " + (report.nets[index] || "Unnamed");
  const matches = report.components.filter(item =>
    [item.reference, reference(item), item.kind, item.guid].some(text => text.toLowerCase().includes(query.trim().toLowerCase())));
  const part = matches.find(item => item.guid === selected) ?? matches[0];
  const connections = useMemo(() =>
  {
    const groups = report.nets.map(() => [] as { item: Component; name: string }[]);
    for (const item of report.components)
    {
      for (const pin of item.pins)
      {
        if (pin.net !== null) { groups[pin.net].push({ item, name: pin.name }); }
      }
    }
    return groups;
  }, [report]);

  function change(item: Component, label: string)
  {
    const next = new Map(edits);
    if (item.reference === label) { next.delete(item.guid); }
    else { next.set(item.guid, label); }
    setEdits(next); setError(""); setSaved("");
  }

  async function save()
  {
    setBusy(true); setError(""); setSaved("");
    try
    {
      const file = await saveMultisimCopy(report.session, [...edits]);
      if (file) { setSaved("Saved " + file); }
    }
    catch (reason) { setError(String(reason)); }
    finally { setBusy(false); }
  }

  return <Dialog title="Multisim Live" className="msjs-viewer" error={error} busy={busy}
    submitLabel="Save a copy…" cancelLabel="Close" showHelp={false} helpAvailable={false}
    onSubmit={() => void save()} onCancel={onClose} initialFocus='input[type="search"]'
    actions={<button type="button" disabled={busy || !edits.size} onClick={() =>
      { setEdits(new Map()); setSaved(""); setError(""); }}>Reset references</button>}>
    <div className="msjs-summary"><strong>{report.name}</strong>
      <span>{count(report.components.length, "component")} · {count(report.nets.length, "net")} · {count(report.connectors.length, "connector")}</span>
    </div>
    <p>Inspect wiring and renumber references in a new file. Your schematic stays open.</p>
    {!!report.connectors.length && <details className="msjs-warning">
      <summary>Connector wiring is unverified. Copies preserve the original connectors.</summary>
      <ul>{report.connectors.map(([guid, kind], i) => <li key={i}>{kind} · {guid}</li>)}</ul>
    </details>}
    <div className="msjs-grid">
      <div className="msjs-index">
        <input aria-label="Find component" type="search" placeholder="Find component" value={query} onChange={event => setQuery(event.target.value)}
          onKeyDown={event =>
          {
            if (event.key === "Enter")
            {
              event.preventDefault();
              if (matches[0]) { setSelected(matches[0].guid); setNet(null); }
            }
          }} />
        <nav aria-label="Multisim components">
          {matches.map(item => <button key={item.guid} type="button" aria-pressed={item === part}
            onClick={() => { setSelected(item.guid); setNet(null); }}>
            <strong>{reference(item) || item.reference}</strong> {item.kind}
            {edits.has(item.guid) && <small> from {item.reference}</small>}
          </button>)}
          {!matches.length && <p>No matching components</p>}
        </nav>
      </div>
      <section aria-label="Component and network details">
        {part && <>
          <h3>{part.kind}</h3>
          <small>Symbol {part.symbol} · ID {part.guid}</small>
          <label>Reference <input aria-label="Reference" value={reference(part)} spellCheck={false}
            onChange={event => change(part, event.target.value)} /></label>
          <small>Original {part.reference}. Change the numeric suffix only.</small>
          {Object.keys(part.parameters).length > 0 && <dl>
            {Object.entries(part.parameters).map(([name, value]) => <div key={name}><dt>{name}</dt><dd>{value ?? "No string value"}</dd></div>)}
          </dl>}
          <table><thead><tr><th>Terminal</th><th>Symbol pin</th><th>Net</th></tr></thead>
            <tbody>{part.pins.map(pin => <tr key={pin.number}><td>{pin.name}</td><td>{pin.number}</td>
              <td>{pin.net === null ? "Unconnected" : <button type="button" onClick={() => setNet(pin.net)}>{netName(pin.net)}</button>}</td>
            </tr>)}</tbody>
          </table>
        </>}
        <label>Trace a net
          <select value={net ?? ""} onChange={event => setNet(event.target.value === "" ? null : Number(event.target.value))}>
            <option value="">Select a net</option>
            {report.nets.map((_, i) => <option key={i} value={i}>{netName(i)}</option>)}
          </select>
        </label>
        {net !== null && <div className="msjs-members">
          {connections[net].map(({ item, name }) => <button type="button" key={JSON.stringify([item.guid, name])}
            onClick={() => { setQuery(""); setSelected(item.guid); }}>{reference(item)} · {name}</button>)}
          {!connections[net].length && "No component terminals"}
        </div>}
      </section>
    </div>
    <div role="status">{saved || (edits.size ? "Edited references · " + edits.size : "Original references")}</div>
  </Dialog>;
}
