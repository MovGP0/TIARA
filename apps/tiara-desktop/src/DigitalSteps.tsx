import { useEffect, useState } from "react";
import type { DigitalChanges, DigitalNode, DigitalPage } from "./bridge";
import { logicDisplay, pulseLevels } from "./pulseLevels";
import type { Point, PulseLevel, Snapshot } from "./types";

export interface LogicMarker { net: number; at: Point; name: string; level: PulseLevel }

interface Session
{
  source: Snapshot;
  original: DigitalPage;
  page: DigitalPage;
  loading: boolean;
  changes: DigitalChanges;
  tick: number;
  playing: boolean;
  ideal: boolean;
}

// The latest event at or before a tick is the held level. The solver sends an
// initial state for every net, including internal gates and ground references.
function eventIndex(node: DigitalNode, tick: number)
{
  let low = 0;
  let high = node.edges.length;
  while (low + 1 < high)
  {
    const mid = Math.floor((low + high) / 2);
    if (node.edges[mid].atPs <= tick) { low = mid; }
    else { high = mid; }
  }
  return low;
}

function level(node: DigitalNode, tick: number) { return node.edges[eventIndex(node, tick)].level; }

function clock(ps: number)
{
  if (ps === 0) { return "0 s"; }
  if (ps % 1e9 === 0) { return `${ps / 1e9} ms`; }
  if (ps % 1e6 === 0) { return `${ps / 1e6} µs`; }
  if (ps % 1e3 === 0) { return `${ps / 1e3} ns`; }
  return `${ps} ps`;
}

export function useDigitalSteps(source: Snapshot, enabled: boolean,
  request: (owner: string, changes: DigitalChanges, startPs: number, ideal: boolean) => Promise<DigitalPage>, report: (message: string) => void)
{
  const [session, setSession] = useState<Session | null>(null);
  const current = session?.source === source ? session : null;
  let next = current?.page.nextPs;
  const markers = current?.page.nodes.flatMap((node) =>
  {
    const index = eventIndex(node, current.tick);
    const after = node.edges[index + 1]?.atPs;
    if (after != null && (next == null || after < next)) { next = after; }
    return node.at ? [{ at: node.at, net: node.net, name: node.name, level: node.edges[index].level }] : [];
  });

  async function loadPage(previous: Session, tick: number, changes: DigitalChanges, ideal = previous.ideal)
  {
    if (!source.interactiveOwner || previous.loading) { return; }
    // The workbench is busy while this request runs. Preserve Play across
    // that interval, and discard the response if the original session ended.
    const pending = { ...previous, loading: true };
    setSession((latest) => latest === previous ? pending : latest);
    report("");
    try
    {
      const page = await request(source.interactiveOwner, changes, tick, ideal);
      const original = ideal === previous.ideal ? previous.original : page;
      setSession((latest) => latest === pending ? { ...previous, tick, page, changes, ideal, original } : latest);
    }
    catch (error)
    {
      setSession((latest) => latest === pending ? { ...previous, playing: false } : latest);
      report(String(error));
    }
  }

  function advance()
  {
    if (!current || current.loading || next == null) { return; }
    const tick = next;
    if (tick === current.page.nextPs) { void loadPage(current, tick, current.changes); }
    else { setSession((latest) => latest === current ? { ...current, tick } : latest); }
  }

  useEffect(() =>
  {
    if (!current) { setSession(null); return; }
    if (current.loading || !current.playing) { return; }
    if (!enabled || next == null) { setSession({ ...current, playing: false }); return; }
    const timer = window.setTimeout(advance, 500);
    return () => window.clearTimeout(timer);
  }, [current, enabled, next]);

  async function start()
  {
    if (current) { setSession(null); return; }
    if (!source.interactiveOwner) { return; }
    report("");
    try
    {
      const original = await request(source.interactiveOwner, {}, 0, false);
      setSession({ source, original, page: original, changes: {}, tick: 0, playing: false, loading: false, ideal: false });
    }
    catch (error) { report(String(error)); }
  }

  async function drive(node: DigitalNode, value: PulseLevel)
  {
    if (!current || !source.interactiveOwner) { return; }
    // Place a user action after the event being inspected. Keeping that
    // event intact also preserves pending transitions between fast toggles.
    const atPs = current.tick + 1;
    const edge = { atPs, level: value };
    const changes = { ...current.changes, [node.net]: [...(current.changes[node.net] ?? []), edge] };
    await loadPage(current, atPs, changes);
  }

  const panel = current && <section className="digital-steps" aria-label="Digital Step-by-Step">
    <strong>Digital Step-by-Step</strong>
    <output aria-label="Simulation time">{clock(current.tick)}</output>
    <button disabled={!enabled || current.loading || next == null || current.playing} onClick={advance}>Step Forward</button>
    <button disabled={!enabled || current.loading || next == null} onClick={() => setSession({ ...current, playing: !current.playing })}>
      {current.playing ? "Pause" : "Play"}
    </button>
    <button disabled={!enabled || current.loading} onClick={() => {
      report("");
      setSession({ ...current, tick: 0, playing: false, changes: {}, page: current.original });
    }}>Reset</button>
    <label title="Restart at time zero with the saved inputs and no gate propagation delays">
      <input type="checkbox" checked={current.ideal} disabled={!enabled || current.loading || current.playing}
        onChange={(event) => void loadPage(current, 0, {}, event.target.checked)} />
      Ideal components
    </label>
    {current.page.nodes.filter((node) => node.input).map((node) =>
    {
      const state = level(node, current.tick);
      const display = logicDisplay[state];
      const disabled = !enabled || current.loading || current.playing || current.tick >= Number.MAX_SAFE_INTEGER;
      return <span className="digital-input" key={node.net}>
        <button disabled={disabled} style={{ backgroundColor: display.color }}
          title={`${node.name} is ${display.name}. Click to drive ${state === "high" ? "low" : "high"} until Reset.`}
          onClick={() => void drive(node, state === "high" ? "low" : "high")}>
          {node.name} {display.symbol}
        </button>
        <select aria-label={`Drive ${node.name}`} value={state} disabled={disabled}
          onChange={(event) => void drive(node, event.target.value as PulseLevel)}>
          {pulseLevels.map((value) => <option key={value} value={value}>{logicDisplay[value].option}</option>)}
        </select>
      </span>;
    })}
    <button disabled={!enabled} aria-label="Close Digital Step-by-Step" onClick={() => setSession(null)}>Close</button>
  </section>;
  return { start, markers, panel };
}
