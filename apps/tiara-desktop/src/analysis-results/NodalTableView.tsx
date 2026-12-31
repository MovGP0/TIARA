import { useLayoutEffect, useMemo, useRef, useState } from "react";
import type { NodalCategory, NodalTable } from "../analysis";
import type { TableLocation } from "./tableLocation";
import { saveNodalTable } from "../bridge";
import "./nodal-table.css";

const categories: NodalCategory[] = ["node", "voltage", "current", "output"];
const filters = { node: "Nodal voltages", voltage: "Other voltages", current: "Currents", output: "Outputs" };
const labels = { node: "Node", voltage: "Voltage", current: "Current", output: "Output" };

function display(value: number)
{
  return String(Number(value.toPrecision(8)));
}

export function NodalTableView({ resultId, table, matches, miss, onLocate }: TableLocation & { resultId: string; table: NodalTable })
{
  const [enabled, setEnabled] = useState(categories);
  const [saving, setSaving] = useState(false);
  const [saved, setSaved] = useState("");
  const [error, setError] = useState("");
  const first = useRef<HTMLTableRowElement>(null);
  const visible = useMemo(() => table.rows.filter(row => enabled.includes(row.category)), [table.rows, enabled]);
  const active = visible.find(row => matches?.has(row));
  useLayoutEffect(() =>
  {
    first.current?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [active, matches, enabled]);

  function toggle(category: NodalCategory)
  {
    setEnabled(current => categories.filter(key => key === category ? !current.includes(key) : current.includes(key)));
    setSaved(""); setError("");
  }
  async function save()
  {
    if (saving || !visible.length) { return; }
    setSaving(true); setSaved(""); setError("");
    try
    {
      const file = await saveNodalTable(resultId, enabled);
      if (file) { setSaved("Saved " + file); }
    }
    catch (why) { setError(String(why)); }
    finally { setSaving(false); }
  }

  const { frequency } = table;
  const ac = frequency != null;
  const title = ac ? "Table of AC results" : "Table of DC results";
  const status = saved || (matches?.size && !active ? "Matching rows are hidden by filters."
    : miss ? "No result at this point." : "");
  return <section className="run-results nodal-table" aria-label={title}>
    <div className="nodal-filters">
      <strong>{ac ? "AC · " + display(frequency) + " Hz" : "DC"}</strong>
      {categories.map(category => <label key={category}>
        <input type="checkbox" checked={enabled.includes(category)} disabled={saving} onChange={() => toggle(category)} />
        {filters[category]}</label>)}
      <span>{visible.length} / {table.rows.length}</span>
      <button type="button" disabled={saving || !visible.length} onClick={() => void save()}
        title="Save the visible rows as text">{saving ? "Saving…" : "Save as text…"}</button>
    </div>
    {error ? <div role="alert">{error}</div> : status && <div role="status" title={status}>{status}</div>}
    {!visible.length ? <div className="result-no-data">No rows in the selected categories.</div>
      : <div className="nodal-scroll" tabIndex={0} aria-label="Result rows">
        <table aria-label={title}>
          <thead><tr>
            <th scope="col">Name</th><th scope="col">Quantity</th>
            <th scope="col" title="Positive voltage node or current origin">From (+)</th>
            <th scope="col" title="Negative voltage node or current destination">To (−)</th>
            <th scope="col">{ac ? "RMS" : "Value"}</th>
            {ac && <th scope="col">Phase{table.basis && " (" + table.basis + ")"}</th>}
          </tr></thead>
          <tbody>{visible.map((row, i) => <tr key={i} ref={row === active ? first : null} aria-current={matches?.has(row) || undefined}>
            <th scope="row">{onLocate
              ? <button className="locate-reading" title="Locate on schematic" onClick={() => onLocate(row)}>{row.name}</button>
              : row.name}</th><td>{labels[row.category]}</td>
            <td>{row.positive || "—"}</td><td>{row.negative || "—"}</td>
            <td title={String(row.value) + " " + row.unit}>{display(row.value)} {row.unit}</td>
            {ac && <td title={row.phase == null ? "Undefined phase" : String(row.phase) + "°"}>
              {row.phase == null ? "—" : display(row.phase) + "°"}</td>}
          </tr>)}</tbody>
        </table>
      </div>}
  </section>;
}
