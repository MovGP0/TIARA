import { useRef, useState } from "react";
import type { DebugModule } from "./types";

export interface Location { module: number; line: number }
interface Props {
  modules: DebugModule[];
  selected: Location;
  breaks: Location[];
  valueOfNet: (net: number) => string;
  select: (location: Location) => void;
  toggle: (location: Location) => void;
}

const panes = ["Locals", "Watches", "Breakpoints"] as const;
interface Watch { module: number; index: number }

export function Inspector({ modules, selected, breaks, valueOfNet, select, toggle }: Props)
{
  const [pane, setPane] = useState<typeof panes[number]>("Locals");
  const [watches, setWatches] = useState<Watch[]>([]);
  const [chosen, setChosen] = useState("");
  const picker = useRef<HTMLSelectElement>(null);
  const unit = modules[selected.module];
  const watched = (m: number, i: number) => watches.some(w => w.module === m && w.index === i);
  function watch(module: number, index: number)
  {
    picker.current?.focus();
    setChosen("");
    setWatches(watched(module, index) ? watches.filter(w => w.module !== module || w.index !== index)
      : [...watches, { module, index }]);
  }
  const locals = pane === "Locals";
  const rows = locals ? unit.signals.map((_, index) => ({ module: selected.module, index })) : watches;
  return <aside className="hdl-inspector" aria-label="Signal inspector">
    <div className="hdl-tabs" role="group" aria-label="Inspect">
      {panes.map(label => <button key={label} aria-pressed={pane === label} onClick={() => setPane(label)}>
        {label}{label === "Watches" && watches.length > 0 && ` (${watches.length})`}
        {label === "Breakpoints" && breaks.length > 0 && ` (${breaks.length})`}
      </button>)}
    </div>
    {pane === "Breakpoints" ? <div className="hdl-list">
      {!breaks.length && <p>Click a circle beside an executable line to set a breakpoint.</p>}
      {breaks.map(location => {
        const { module, line } = location;
        const path = modules[module].path;
        return <div key={module + ":" + line} className="hdl-entry">
          <button aria-label={`${path} · Line ${line}`} onClick={() => select(location)}>{path} · Line {line}</button>
          <button aria-label={`Remove breakpoint at ${path} line ${line}`} onClick={() => toggle(location)}>×</button>
        </div>;
      })}
    </div> : <>
      {locals ? <p>{unit.path} · {unit.name}</p> : <div className="hdl-picker">
        <select ref={picker} aria-label="Signal to watch" value={chosen} onChange={event => setChosen(event.target.value)}>
          <option value="">Select a signal…</option>
          {modules.map((m, n) => <optgroup key={n} label={m.path}>
            {m.signals.map((signal, i) => <option key={i} value={`${n}:${i}`} disabled={watched(n, i)}>
              {m.path} · {signal.name}
            </option>)}
          </optgroup>)}
        </select>
        <button disabled={!chosen} onClick={() => {
          const [module, index] = chosen.split(":").map(Number);
          watch(module, index);
        }}>Add watch</button>
      </div>}
      <div className="hdl-list">
        {!rows.length ? <p>{locals ? "No local signals." : "Choose a signal above or add it from Locals."}</p> :
          <table aria-label={pane}>
            <thead><tr><th>Signal</th><th>{locals ? "Kind" : "Instance"}</th><th>Value</th><th>Watch</th></tr></thead>
            <tbody>{rows.map(({ module, index }) => {
              const { path, signals } = modules[module];
              const { name, net, kind } = signals[index];
              const value = valueOfNet(net);
              const remove = watched(module, index);
              const label = `${remove ? "Remove watch" : "Watch"} ${path} · ${name}`;
              return <tr key={module + ":" + index}>
                <td>{name}</td><td>{locals ? kind : path}</td><td><strong data-value={value}>{value}</strong></td>
                <td><button title={label} aria-label={label} aria-pressed={locals ? remove : undefined}
                  onClick={() => watch(module, index)}>{locals ? remove ? "✓" : "+" : "×"}</button></td>
              </tr>;
            })}</tbody>
          </table>}
      </div>
    </>}
  </aside>;
}
