import { useId, useState } from "react";
import { engineeringReading } from "../analysis-results/axes";
import { trapFocus, useModal } from "../shared/modal";
import "./netlist-symbolic.css";

const titles = {
  dcSymbolicResult: "DC Result",
  dcSemiSymbolicResult: "Semi-symbolic DC Result",
  acSymbolicResult: "AC Result",
  acSemiSymbolicResult: "Semi-symbolic AC Result",
  acTransfer: "AC transfer",
  acSemiSymbolicTransfer: "Semi-symbolic AC transfer",
  polesAndZeros: "Poles and Zeros",
  semiSymbolicTransient: "Semi-symbolic transient",
};

export interface SymbolicSettings
{
  kind: keyof typeof titles;
  node?: string;
  source?: string;
}

type Root = [number, number];

export interface SymbolicReport extends SymbolicSettings
{
  node: string;
  nodes: string[];
  sources: string[];
  expression: string;
  text: string;
  drives: { name: string; magnitude: number; degrees: number }[];
  roots?: { poles: Root[]; zeros: Root[] };
}

interface Props
{
  data: SymbolicReport;
  busy: boolean;
  run: (settings: SymbolicSettings) => Promise<string>;
  close: () => void;
}

function Roots({ name, roots }: { name: string; roots: Root[] })
{
  return <section>
    <h3>{name} ({roots.length})</h3>
    {!roots.length ? <p>None</p> : <table aria-label={name}>
      <thead><tr><th>Real [1/s]</th><th>Imaginary [1/s]</th></tr></thead>
      <tbody>{roots.map(([real, imaginary], index) => <tr key={index}>
        <td title={String(real)}>{Number(real.toPrecision(8))}</td>
        <td title={String(imaginary)}>{Number(imaginary.toPrecision(8))}</td>
      </tr>)}</tbody>
    </table>}
  </section>;
}

export function SymbolicAnalysis({ data, busy, run, close }: Props)
{
  const ref = useModal();
  const id = useId();
  const [node, setNode] = useState(data.node);
  const [source, setSource] = useState(data.source);
  const [error, setError] = useState("");
  const pending = node !== data.node || source !== data.source;

  async function calculate()
  {
    if (busy) { return; }
    setError(await run({ kind: data.kind, node, ...(source ? { source } : {}) }));
  }

  return <dialog ref={ref} className="workbench-dialog netlist-symbolic" aria-labelledby={id} aria-busy={busy}
    onCancel={event => { event.preventDefault(); if (!busy) { close(); } }}
    onKeyDown={event => { event.stopPropagation(); trapFocus(event, ref.current!); }}>
    <header>
      <h2 id={id}>{titles[data.kind]}</h2>
      <button type="button" aria-label="Close symbolic analysis" disabled={busy} onClick={close}>×</button>
    </header>
    <form onSubmit={event => { event.preventDefault(); void calculate(); }}>
      <fieldset className="dialog-fields" disabled={busy}>
        <label>Output node <select value={node} onChange={event => setNode(event.target.value)}>
          {data.nodes.map(name => <option key={name}>{name}</option>)}
        </select></label>
        {data.source && <label>Input source <select value={source} onChange={event => setSource(event.target.value)}>
          {data.sources.map(name => <option key={name}>{name}</option>)}
        </select></label>}
        <button type="submit" className="primary">Calculate</button>
      </fieldset>
      {error && <p role="alert">{error}</p>}
      {pending && <p role="status">Calculate to update the result for the new selection.</p>}
      <div className="symbolic-result" aria-live="polite">
        <textarea readOnly aria-label="Symbolic expression" value={data.expression}
          rows={Math.min(8, Math.max(2, Math.ceil(data.expression.length / 60)))}
          onFocus={event => event.currentTarget.select()} />
        <p>{data.text}</p>
        {data.drives.length > 0 && <table aria-label="AC sources">
          <thead><tr><th>Source</th><th>Amplitude</th><th>Phase</th></tr></thead>
          <tbody>{data.drives.map(drive => <tr key={drive.name}>
            <th scope="row">{drive.name}</th>
            <td>{engineeringReading(drive.magnitude, /^i/i.test(drive.name) ? "A" : "V")}</td>
            <td>{drive.magnitude === 0 ? "—" : drive.degrees + "°"}</td>
          </tr>)}</tbody>
        </table>}
        {data.roots && <div className="symbolic-roots">
          <Roots name="Poles" roots={data.roots.poles} />
          <Roots name="Zeros" roots={data.roots.zeros} />
        </div>}
      </div>
      <footer>
        <span>Reference node 0</span><span className="toolbar-spacer" />
        <button type="button" onClick={close} disabled={busy}>Close</button>
      </footer>
    </form>
  </dialog>;
}
