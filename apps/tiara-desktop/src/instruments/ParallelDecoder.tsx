import { useMemo, useState } from "react";
import { PanelKey } from "./controls/PanelControls";
import { downloadCsv } from "./csv";
import type { LogicCapture } from "./digitalTypes";
import { parallelEvents, type ParallelConfig } from "./parallelDecode";

const lanes = Array.from({ length: 16 }, (_, i) => i);
const pageSize = 32;

export function ParallelDecoder({ capture, locate }: { capture?: LogicCapture | null; locate: (div: number) => void })
{
  const [config, configure] = useState<ParallelConfig>({
    lanes: [0, 1], clock: null, falling: false, inverted: false, msbFirst: false, radix: 16,
  });
  const [offset, setOffset] = useState(0);
  const [open, expand] = useState(false);
  const events = useMemo(() => open && capture ? parallelEvents(capture, config) : [], [capture, config, open]);
  const start = offset < events.length ? offset : 0;
  function edit(patch: Partial<ParallelConfig>)
  {
    configure({ ...config, ...patch });
    setOffset(0);
  }
  function resize(width: number)
  {
    const next = [...config.lanes, ...lanes.filter(i => !config.lanes.includes(i))].slice(0, width);
    edit({ lanes: next });
  }
  function remap(index: number, lane: number)
  {
    const next = [...config.lanes];
    const other = next.indexOf(lane);
    if (other !== -1) { next[other] = next[index]; }
    next[index] = lane;
    edit({ lanes: next });
  }
  const choices = lanes.map(i => <option key={i} value={i}>D{i}</option>);
  const missing = capture && [...config.lanes, ...(config.clock === null ? [] : [config.clock])]
    .filter(i => !capture.channels[i].length);
  return <details className="parallel-decode" onToggle={event => expand(event.currentTarget.open)}>
    <summary>Parallel decoder · {config.lanes.length} bits</summary>
    <div className="parallel-fields">
      <label>Width<select value={config.lanes.length} onChange={event => resize(Number(event.target.value))}>
        {lanes.map(i => <option key={i}>{i + 1}</option>)}
      </select></label>
      <label>Sample clock<select value={config.clock ?? ""} onChange={event =>
        edit({ clock: event.target.value === "" ? null : Number(event.target.value) })}>
        <option value="">On change</option>{choices}
      </select></label>
      <label>Sample edge<select disabled={config.clock === null} value={Number(config.falling)}
        onChange={event => edit({ falling: event.target.value === "1" })}>
        <option value={0}>Rising</option><option value={1}>Falling</option>
      </select></label>
      <label>Bit order<select value={Number(config.msbFirst)} onChange={event => edit({ msbFirst: event.target.value === "1" })}>
        <option value={0}>LSB first</option><option value={1}>MSB first</option>
      </select></label>
      <label>Data polarity<select value={Number(config.inverted)} onChange={event => edit({ inverted: event.target.value === "1" })}>
        <option value={0}>Normal</option><option value={1}>Inverted</option>
      </select></label>
      <label>Radix<select value={config.radix} onChange={event => edit({ radix: Number(event.target.value) })}>
        <option value={2}>Binary</option><option value={8}>Octal</option>
        <option value={10}>Decimal</option><option value={16}>Hex</option>
      </select></label>
    </div>
    <div className="parallel-fields">
      {config.lanes.map((lane, i) => <label key={i}>Bit {config.msbFirst ? config.lanes.length - i - 1 : i}
        <select value={lane} onChange={event => remap(i, Number(event.target.value))}>{choices}</select>
      </label>)}
    </div>
    {!capture ? <small>Capture a trace to decode it.</small> : missing?.length ?
      <small>Connect and enable {missing.map(i => "D" + i).join(", ")}.</small> : <>
      <div className="logic-actions">
        <small>{events.length} events · Select a time to move cursor A.</small>
        <PanelKey disabled={!start} onPress={() => setOffset(start - pageSize)}>Previous</PanelKey>
        <PanelKey disabled={events.length <= start + pageSize} onPress={() => setOffset(start + pageSize)}>Next</PanelKey>
        <PanelKey disabled={!events.length} onPress={() => downloadCsv("parallel.csv", "time_ps,bits,value_base_" + config.radix,
          events.map(e => [e.atPs, e.bits, e.value]))}>Export events</PanelKey>
      </div>
      <table aria-label="Parallel events">
        <thead><tr><th>Time (ps)</th><th>Bits</th><th>Value</th></tr></thead>
        <tbody>{events.slice(start, start + pageSize).map(e => <tr key={e.atPs}>
          <td><button type="button" onClick={() =>
            locate((e.atPs - capture.startPs) * 10 / (capture.endPs - capture.startPs) - 5)}>{e.atPs}</button></td>
          <td>{e.bits}</td><td>{e.value}</td>
        </tr>)}</tbody>
      </table>
    </>}
  </details>;
}
