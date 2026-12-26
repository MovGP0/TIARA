import { useState } from "react";
import type { LogicCapture, LogicSettings, Transition } from "./digitalTypes";
import "./logic-display.css";

const levelName = { high: "1", low: "0", dontCare: "X", highImpedance: "Z" };
const y = { high: 4, low: 22, dontCare: 13, highImpedance: 13 };
const palette = { high: "#88f3c6", low: "#83c6fa", edge: "#ffda64" };
const inks = ["#ffa663", "#c5a2ff"];

type WindowTime = Pick<LogicCapture, "startPs" | "endPs" | "triggerPs">;
type Reference = WindowTime & {
  samples: Transition[]; label: string; lane: number; visible: boolean; shiftNs: number;
};

function anchor(record: WindowTime)
{
  return record.triggerPs ?? record.startPs;
}

function Trace({ transitions, record, view, colors, shift = 0, ink }: {
  transitions: Transition[]; record: WindowTime; view: WindowTime; colors: typeof palette; shift?: number; ink?: string;
})
{
  const path = { high: "", low: "", edge: "", dontCare: "", highImpedance: "" };
  const offset = anchor(view) - anchor(record) + shift;
  const x = (ps: number) => Math.round((ps - view.startPs + offset) * 1000 / Math.max(1, view.endPs - view.startPs));
  for (let i = 0; i < transitions.length; i++)
  {
    const { level, atPs } = transitions[i];
    const a = x(atPs);
    const b = x(transitions[i + 1]?.atPs ?? record.endPs);
    const prior = transitions[i - 1]?.level;
    if (prior && y[prior] !== y[level]) { path.edge += "M" + a + " " + y[prior] + "V" + y[level]; }
    const uncertain = level === "dontCare" || level === "highImpedance";
    if (b > a || uncertain) { path[level] += "M" + a + " " + y[level] + "H" + Math.max(a + 1, b); }
  }
  return <g stroke={ink} strokeDasharray={ink ? "6 3" : undefined} transform={ink ? "translate(0 -2)" : undefined}>
    <path d={path.high} stroke={ink ?? colors.high} />
    <path d={path.low} stroke={ink ?? colors.low} />
    <path d={path.edge} stroke={ink ?? colors.edge} />
    <path d={path.dontCare} stroke={ink ?? "#fb958c"} strokeWidth={5} />
    <path d={path.highImpedance} stroke={ink ?? "#edb7ff"} strokeDasharray="2 3" />
  </g>;
}

export function Timing({ capture, settings, selected, select }: {
  capture?: LogicCapture | null; settings: LogicSettings; selected: number; select: (i: number) => void;
})
{
  const [colors, paint] = useState(palette);
  const [order, arrange] = useState(() => settings.channels.map((_, i) => i));
  const [heights, resize] = useState(() => order.map(() => 26));
  const [refs, store] = useState<(Reference | null)[]>([null, null]);
  const enabled = order.filter(i => settings.channels[i].enabled);
  const position = enabled.indexOf(selected);
  const name = (i: number) => settings.channels[i].label || "D" + i;
  function move(to: number)
  {
    const next = [...order];
    const a = order.indexOf(selected);
    const b = order.indexOf(enabled[to]);
    [next[a], next[b]] = [next[b], next[a]];
    arrange(next);
  }
  function update(slot: number, ref: Reference | null)
  {
    store(previous => previous.map((item, index) => index === slot ? ref : item));
  }
  function save(slot: number)
  {
    if (!capture || position < 0 || !capture.channels[selected]?.length) { return; }
    const { startPs, endPs, triggerPs } = capture;
    update(slot, { startPs, endPs, triggerPs, samples: structuredClone(capture.channels[selected]),
      label: name(selected), lane: selected, visible: true, shiftNs: 0 });
  }
  const { cursors } = settings;
  const time = (div: number) => capture && capture.startPs + (div + 5) * (capture.endPs - capture.startPs) / 10;
  const cursorTimes = cursors.enabled ? cursors.timeDiv.map(time) : [capture?.endPs];
  const values = <T extends { atPs: number }>(items: T[], describe: (item: T) => string) =>
    cursorTimes.map(ps =>
    {
      if (ps == null) { return "—"; }
      for (let i = items.length - 1; i >= 0; i--)
      {
        if (items[i].atPs <= ps) { return describe(items[i]); }
      }
      return "—";
    }).join(" / ");
  return <div className="timing">
    <div className="timing-traces">
      {enabled.map(i =>
      {
        const transitions = capture?.channels[i] ?? [];
        const overlays = refs.map((ref, slot) => ref?.visible && ref.lane === i ? { ref, slot } : null)
          .filter(item => item !== null);
        const view = capture ?? overlays[0]?.ref;
        return <button key={i} type="button" aria-pressed={i === selected} style={{ height: heights[i] }}
          onClick={() => select(i)}>
          <b title={"D" + i + " · " + name(i)}>{name(i)}</b>
          <span>{values(transitions, item => levelName[item.level])}</span>
          {view && (transitions.length > 0 || overlays.length > 0) &&
            <svg viewBox="0 0 1000 26" preserveAspectRatio="none" aria-hidden="true">
              {capture && <Trace transitions={transitions} record={capture} view={view} colors={colors} />}
              {overlays.map(({ ref, slot }) =>
                <Trace key={slot} transitions={ref.samples} record={ref} view={view} colors={colors}
                  shift={ref.shiftNs * 1000} ink={inks[slot]} />)}
            </svg>}
        </button>;
      })}
      <div className="timing-grid">
        {capture && capture.triggerPs !== null && <i className="logic-trigger"
          style={{ left: (capture.triggerPs - capture.startPs) * 100 / (capture.endPs - capture.startPs) + "%" }}>T</i>}
        {cursors.enabled && cursors.timeDiv.map((div, i) =>
          <i className="logic-marker" key={i} style={{ left: (div + 5) * 10 + "%" }}>{i === 0 ? "A" : "B"}</i>)}
      </div>
    </div>
    {capture?.buses.map(({ group, words }) =>
      <div key={group} className="logic-bus">Bus {group} · {values(words, word => word.bits)}</div>)}
    <small>Values at {cursors.enabled ? "A / B" : "end"} · <b>X unknown</b> · <em>Z high impedance</em></small>
    <details className="logic-display">
      <summary>Trace layout · D{selected}</summary>
      <div>
        <button type="button" onClick={() => arrange([...order].sort((a, b) => a - b))}>Ascending</button>
        <button type="button" onClick={() => arrange([...order].sort((a, b) => b - a))}>Descending</button>
        <button type="button" disabled={position <= 0} onClick={() => move(position - 1)}>Move up</button>
        <button type="button" disabled={position < 0 || position === enabled.length - 1}
          onClick={() => move(position + 1)}>Move down</button>
        <label>Trace height<select value={heights[selected]} onChange={event =>
          resize(heights.map((height, i) => i === selected ? Number(event.target.value) : height))}>
          <option value={18}>Compact</option><option value={26}>Normal</option><option value={44}>Large</option>
        </select></label>
        {(["high", "low", "edge"] as const).map(key =>
          <label key={key}>{key}<input type="color" value={colors[key]}
            onChange={event => paint({ ...colors, [key]: event.target.value })} /></label>)}
      </div>
    </details>
    <details className="logic-display">
      <summary>Reference traces · aligned at trigger or start</summary>
      {refs.map((ref, slot) => <div key={slot} role="group" aria-label={"Reference " + (slot + 1)}>
        <strong style={{ color: inks[slot] }}>R{slot + 1} · {ref?.label ?? "Empty"}</strong>
        <button type="button" disabled={position < 0 || !capture?.channels[selected]?.length}
          onClick={() => save(slot)}>{ref ? "Replace" : "Save"} D{selected}</button>
        {ref && <>
          <label><input type="checkbox" checked={ref.visible} onChange={() => update(slot, { ...ref, visible: !ref.visible })} /> Show</label>
          <label>Overlay on<select value={ref.lane} onChange={event => update(slot, { ...ref, lane: Number(event.target.value) })}>
            {order.map(i => <option key={i} value={i} disabled={!settings.channels[i].enabled}>D{i}{settings.channels[i].enabled ? "" : " · Off"}</option>)}
          </select></label>
          <label>Shift (ns)<input type="number" step="any" defaultValue={ref.shiftNs} key={ref.shiftNs}
            onBlur={event =>
            {
              const shiftNs = event.target.valueAsNumber;
              if (Number.isFinite(shiftNs * 1000)) { update(slot, { ...ref, shiftNs }); }
              else { event.target.value = String(ref.shiftNs); }
            }} onKeyDown={event => { if (event.key === "Enter") { event.currentTarget.blur(); } }} /></label>
          <button type="button" onClick={() => update(slot, null)}>Remove</button>
        </>}
      </div>)}
    </details>
  </div>;
}
