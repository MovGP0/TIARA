import { useState } from "react";
import { PanelKey } from "./controls/PanelControls";
import { clockSeconds, pageDuration } from "./powerClock";
import type { Delay, DelayCondition, DelayCursor, DelayGroup, PowerControl, SupplySettings } from "./powerTypes";
import "./supply-delay.css";

type Row = { enabled: boolean; seconds: string };
const pageSize = 6;
const units = { voltage: "V", current: "A", power: "W" };
const conditions = (["voltage", "current", "power"] as const).flatMap(quantity =>
  (["below", "above"] as const).map(comparison => ({ quantity, comparison })));
function key(condition?: Omit<DelayCondition, "value"> | null)
{
  return condition ? condition.quantity + "-" + condition.comparison : "";
}

function Preview({ groups, offset, active }: { groups: DelayGroup[]; offset: number; active: number | null })
{
  const time = groups.reduce((sum, group) => sum + group.seconds, 0);
  let edge = 0;
  const steps = groups.map(group =>
  {
    const left = edge;
    edge += 400 * group.seconds / time;
    return { left, right: edge, y: group.enabled ? 12 : 84 };
  });
  const path = steps.map((step, i) => (i ? "V" : "M0 ") + step.y + "H" + step.right).join(" ");
  return <div className="timer-preview">
    <div><span>Output state</span><b>Page · {pageDuration(groups)}</b></div>
    <svg viewBox="0 0 442 96" role="img" aria-label="Delayer output state versus time">
      <text x="6" y="16">On</text><text x="6" y="88">Off</text>
      <g transform="translate(36 0)">
        {steps.map(({ left, right, y }, i) => <g key={i}>
          <rect x={left} y="0" height="96" width={right - left}
            fill={active === i ? "#76dbff33" : y === 12 ? "#ffda6412" : "none"} />
          <line x1={left} x2={left} y1="0" y2="96" stroke="#516578" />
          {right - left >= 38 && <text x={(left + right) / 2} y="52" textAnchor="middle">{offset + i}</text>}
        </g>)}
        <path d={path} fill="none" stroke="#ffda64" strokeWidth="2.5" />
      </g>
    </svg>
  </div>;
}

function status(cursor: DelayCursor | undefined, dirty: boolean, blocked: boolean)
{
  if (cursor?.enabled) { return "Running on simulation time. A manual output switch cancels the delayer."; }
  if (blocked) { return "Stop all timers and use the tracking leader for linked outputs."; }
  if (dirty) { return "Apply edits before switching channels."; }
  switch (cursor?.stop)
  {
    case "condition": return "Stopped early. The measured output met the stop condition.";
    case "protection": return "Protection tripped. Reset trips before restarting.";
    case "finished": return "All cycles finished.";
    case "interrupted": return "Delayer interrupted.";
    default: return "Enabling the delayer applies group 0 on the next sample.";
  }
}

export function SupplyDelay({ settings, selected, cursor, disabled, blocked, send }: {
  settings: SupplySettings; selected: number; cursor?: DelayCursor; disabled: boolean; blocked: boolean;
  send: (action: PowerControl) => Promise<void>;
})
{
  const saved = settings.delays?.[selected];
  const [rows, setRows] = useState<Row[]>(() => saved?.groups.map(g => ({ ...g, seconds: String(g.seconds) })) ??
    [{ enabled: false, seconds: "1" }, { enabled: true, seconds: "1" }]);
  const [count, setCount] = useState(String(rows.length));
  const [cycles, setCycles] = useState(String(saved?.cycles ?? 1));
  const [continuous, loop] = useState(saved?.cycles === null);
  const [end, setEnd] = useState<Delay["end"]>(saved?.end ?? "off");
  const [condition, setCondition] = useState(key(saved?.condition));
  const [value, setValue] = useState(String(saved?.condition?.value ?? 0));
  const [offset, setOffset] = useState(0);
  const active = !!cursor?.enabled;
  const current = active && cursor.group !== null ? cursor.group - offset : null;
  const groups = rows.map(r => ({ enabled: r.enabled, seconds: Number(r.seconds) }));
  const rule = conditions.find(c => key(c) === condition);
  const volts = selected === 2 ? 5 : 30;
  const max = rule?.quantity === "current" ? 3 : rule?.quantity === "power" ? volts * 3 : volts;
  const delay: Delay = { groups, cycles: continuous ? null : Number(cycles), end,
    condition: rule ? { ...rule, value: Number(value) } : null };
  const invalid = groups.findIndex(g => !(g.seconds >= 1e-12 && g.seconds <= clockSeconds));
  const error = Number(count) !== rows.length ? "Use 1–2048 groups." :
    !continuous && (!Number.isInteger(Number(cycles)) || Number(cycles) < 1 || Number(cycles) > 99999) ? "Use 1–99999 cycles." :
    invalid !== -1 ? "Group " + invalid + " needs a delay of 1 ps to " + clockSeconds + " s." :
    rule && (!value || !(Number(value) >= 0 && Number(value) <= max)) ? "Use a stop value from 0 to " + max + " " + units[rule.quantity] + "." : "";
  const dirty = !saved || delay.cycles !== saved.cycles || end !== saved.end || condition !== key(saved.condition) ||
    delay.condition?.value !== saved.condition?.value || groups.length !== saved.groups.length ||
    groups.some((g, i) => g.enabled !== saved.groups[i].enabled || g.seconds !== saved.groups[i].seconds);
  function resize(text: string)
  {
    setCount(text);
    const n = Number(text);
    if (!Number.isInteger(n) || n < 1 || n > 2048) { return; }
    setRows(Array.from({ length: n }, (_, i) => rows[Math.min(i, rows.length - 1)]));
    if (offset >= n) { setOffset(pageSize * Math.floor((n - 1) / pageSize)); }
  }
  function apply()
  {
    const delays = [...(settings.delays ?? [null, null, null])];
    delays[selected] = delay;
    void send({ settings: { ...settings, delays } });
  }
  const alternate = (first: boolean) => setRows(rows.map((r, i) => ({ ...r, enabled: (i % 2 === 0) === first })));
  const page = rows.slice(offset, offset + pageSize);
  return <div className="supply-timer supply-delay">
    <fieldset disabled={disabled || active}>
      <div className="timer-parameters">
        <label>Groups<input type="number" min={1} max={2048} value={count} onChange={e => resize(e.target.value)} /></label>
        <label>Cycles<input type="number" min={1} max={99999} disabled={continuous} value={cycles} onChange={e => setCycles(e.target.value)} /></label>
        <label><input type="checkbox" checked={continuous} onChange={e => loop(e.target.checked)} />Continuous</label>
        <label>End state<select value={end} onChange={e => setEnd(e.target.value as Delay["end"])}>
          <option value="off">Output off</option><option value="on">Output on</option><option value="last">Last state</option>
        </select></label>
      </div>
      <div className="delay-condition">
        <label>Stop condition<select value={condition} onChange={e => setCondition(e.target.value)}>
          <option value="">None</option>
          {conditions.map(c => <option value={key(c)} key={key(c)}>
            {c.quantity[0].toUpperCase() + c.quantity.slice(1) + " " + c.comparison}
          </option>)}
        </select></label>
        {rule && <label>Stop value ({units[rule.quantity]})<input type="number" min={0} step="any" max={max}
          value={value} onChange={e => setValue(e.target.value)} /></label>}
      </div>
      {error ? <span role="alert">{error}</span> :
        <Preview groups={groups.slice(offset, offset + pageSize)} offset={offset} active={current} />}
      <div className="power-keys">
        <span>Alternate states</span>
        <PanelKey onPress={() => alternate(false)}>Off → On</PanelKey>
        <PanelKey onPress={() => alternate(true)}>On → Off</PanelKey>
      </div>
      <div className="timer-row"><span>No.</span><span>Output</span><span>Delay (s)</span></div>
      {page.map((r, i) =>
      {
        const index = offset + i;
        const change = (patch: Partial<Row>) => setRows(rows.map((g, j) => j === index ? { ...g, ...patch } : g));
        return <div key={index} className="timer-row" data-current={i === current}>
          <b>{index}</b>
          <select aria-label={"Group " + index + " output"} value={r.enabled ? "on" : "off"}
            onChange={e => change({ enabled: e.target.value === "on" })}>
            <option value="off">Off</option><option value="on">On</option>
          </select>
          <input type="number" min={1e-12} max={clockSeconds} step="any" aria-label={"Group " + index + " delay"}
            value={r.seconds} onChange={e => change({ seconds: e.target.value })} />
        </div>;
      })}
    </fieldset>
    {rows.length > pageSize && <div className="power-keys">
      <PanelKey disabled={!offset} onPress={() => setOffset(offset - pageSize)}>Previous</PanelKey>
      <select aria-label="Delay page" value={offset} onChange={e => setOffset(Number(e.target.value))}>
        {Array.from({ length: Math.ceil(rows.length / pageSize) }, (_, n) =>
          <option key={n} value={n * pageSize}>{n * pageSize}–{Math.min(rows.length, (n + 1) * pageSize) - 1}</option>)}
      </select>
      <PanelKey disabled={offset + pageSize >= rows.length} onPress={() => setOffset(offset + pageSize)}>Next</PanelKey>
    </div>}
    <div className="power-keys">
      <PanelKey disabled={disabled || active || !!error || !dirty} onPress={apply}>Apply delay</PanelKey>
      <PanelKey pressed={active} disabled={disabled || (!active && (!!error || dirty || blocked))}
        onPress={() => send({ delayer: { channel: selected + 1, enabled: !active } })}>{active ? "Stop delayer" : "Enable delayer"}</PanelKey>
    </div>
    <small>{status(cursor, dirty, blocked)}</small>
  </div>;
}
