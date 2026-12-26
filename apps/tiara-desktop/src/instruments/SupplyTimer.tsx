import { useState } from "react";
import { PanelKey } from "./controls/PanelControls";
import { readingText } from "./controls/units";
import { clockSeconds, pageDuration } from "./powerClock";
import type { SupplySettings, PowerControl, TimerProgram, TimerCursor, TimerGroup } from "./powerTypes";

const pageSize = 6;
const fields = ["volts", "currentLimit", "seconds"] as const;
type Row = Record<typeof fields[number], string>;
const row = ({ volts, currentLimit, seconds }: TimerGroup): Row =>
  ({ volts: String(volts), currentLimit: String(currentLimit), seconds: String(seconds) });
const toGroup = (r: Row): TimerGroup => ({ volts: Number(r.volts), currentLimit: Number(r.currentLimit), seconds: Number(r.seconds) });

function Preview({ groups, active }: { groups: TimerGroup[]; active: number | null })
{
  const seconds = groups.reduce((s, g) => s + g.seconds, 0);
  const maxVolts = Math.max(...groups.map(g => g.volts)) || 1;
  const maxCurrent = Math.max(...groups.map(g => g.currentLimit)) || 1;
  let left = 0;
  const steps = groups.map(({ volts, currentLimit, seconds: duration }) =>
  {
    const x = left;
    left += 448 * duration / seconds;
    return { x, right: left, v: 91 - volts / maxVolts * 82, a: 91 - currentLimit / maxCurrent * 82 };
  });
  const path = (key: "v" | "a") => steps.map((step, i) => (i ? "V" : "M0 ") + step[key] + "H" + step.right).join(" ");
  const current = active === null ? null : steps[active];
  return <div className="timer-preview">
    <div><span>V · {readingText(maxVolts, "V")}</span><b>Page · {pageDuration(groups)}</b>
      <span>A · {readingText(maxCurrent, "A")}</span></div>
    <svg viewBox="0 0 448 100" preserveAspectRatio="none" role="img" aria-label="Timer voltage and current limit versus time">
      {current && <rect x={current.x} width={current.right - current.x} height="100" fill="#ffffff1c" />}
      {steps.map((s, i) => <line key={i} x1={s.x} x2={s.x} y1="0" y2="100" stroke="#516578" />)}
      <path d={path("v")} fill="none" stroke="#ffda64" strokeWidth="2.5" />
      <path d={path("a")} fill="none" stroke="#76dbff" strokeWidth="2" strokeDasharray="5 3" />
    </svg>
  </div>;
}

export function SupplyTimer({ settings, selected, cursor, disabled, blocked, send }: {
  settings: SupplySettings; selected: number; cursor?: TimerCursor; disabled: boolean; blocked: boolean;
  send: (action: PowerControl) => Promise<void>;
})
{
  const program = settings.programs?.[selected];
  const [rows, setRows] = useState<Row[]>(() => program?.groups.map(row) ?? [row({ ...settings.channels[selected], seconds: 1 })]);
  const [count, setCount] = useState(String(rows.length));
  const [cycles, setCycles] = useState(String(program?.cycles ?? 1));
  const [continuous, loop] = useState(program?.cycles === null);
  const [end, setEnd] = useState<TimerProgram["end"]>(program?.end ?? "off");
  const [offset, setOffset] = useState(0);
  const channel = selected + 1;
  const active = !!cursor?.enabled;
  const limit = selected === 2 ? 5 : 30;
  const groups = rows.map(toGroup);
  const sequence: TimerProgram = { groups, cycles: continuous ? null : Number(cycles), end };
  const dirty = !program || program.cycles !== sequence.cycles || program.end !== end ||
    groups.length !== program.groups.length || groups.some((group, i) => fields.some(field => program.groups[i][field] !== group[field]));
  const invalid = rows.findIndex((r, i) =>
  {
    const group = groups[i];
    return fields.some(field => !r[field].trim() || !Number.isFinite(group[field]))
      || group.volts < 0 || group.volts > limit || group.currentLimit < 0 || group.currentLimit > 3
      || group.seconds < 1e-12 || group.seconds > clockSeconds;
  });
  const error = Number(count) !== rows.length ? "Use 1–2048 groups." :
    !continuous && (!Number.isInteger(Number(cycles)) || Number(cycles) < 1 || Number(cycles) > 99999) ? "Use 1–99999 cycles." :
    invalid !== -1 ? "Group " + invalid + " needs 0–" + limit + " V, 0–3 A and 1 ps to " + clockSeconds + " s." : "";
  function resize(value: string)
  {
    setCount(value);
    const n = Number(value);
    if (!Number.isInteger(n) || n < 1 || n > 2048) { return; }
    setRows(Array.from({ length: n }, (_, i) => rows[Math.min(i, rows.length - 1)]));
    if (offset >= n) { setOffset(pageSize * Math.floor((n - 1) / pageSize)); }
  }
  function apply()
  {
    const programs = [...(settings.programs ?? [null, null, null])];
    programs[selected] = sequence;
    void send({ settings: { ...settings, programs } });
  }
  const page = rows.slice(offset, offset + pageSize);
  const current = active && cursor.group !== null ? cursor.group - offset : null;
  return <div className="supply-timer">
    <fieldset disabled={disabled || active}>
      <div className="timer-parameters">
        <label>Groups<input type="number" min={1} max={2048} value={count} onChange={e => resize(e.target.value)} /></label>
        <label>Cycles<input type="number" min={1} max={99999} value={cycles} disabled={continuous} onChange={e => setCycles(e.target.value)} /></label>
        <label><input type="checkbox" checked={continuous} onChange={e => loop(e.target.checked)} />Continuous</label>
        <label>End state<select value={end} disabled={continuous} onChange={e => setEnd(e.target.value as TimerProgram["end"])}>
          <option value="off">Output off</option><option value="last">Last state</option>
        </select></label>
      </div>
      {error ? <span role="alert">{error}</span> : <Preview groups={groups.slice(offset, offset + pageSize)} active={current} />}
      <div className="timer-row"><span>No.</span><span>Voltage (V)</span><span>Limit (A)</span><span>Duration (s)</span></div>
      {page.map((r, i) => <div key={offset + i} className="timer-row" data-current={i === current}>
        <b>{offset + i}</b>
        {fields.map((field, j) => <input type="number" step="any" key={field}
          min={j === 2 ? 1e-12 : 0} max={[limit, 3, clockSeconds][j]}
          aria-label={"Group " + (offset + i) + " " + ["voltage", "current limit", "duration"][j]}
          value={r[field]} onChange={e => setRows(rows.map((item, index) =>
            index === offset + i ? { ...item, [field]: e.target.value } : item))} />)}
      </div>)}
    </fieldset>
    {rows.length > pageSize && <div className="power-keys">
      <PanelKey disabled={!offset} onPress={() => setOffset(offset - pageSize)}>Previous</PanelKey>
      <span>{offset}–{offset + page.length - 1} of {rows.length}</span>
      <PanelKey disabled={offset + pageSize >= rows.length} onPress={() => setOffset(offset + pageSize)}>Next</PanelKey>
    </div>}
    <div className="power-keys">
      <PanelKey disabled={disabled || active || !!error || !dirty} onPress={apply}>Apply program</PanelKey>
      <PanelKey pressed={active} disabled={disabled || (!active && (dirty || !!error || blocked))}
        onPress={() => send({ timer: { channel, enabled: !active } })}>{active ? "Stop timer" : "Enable timer"}</PanelKey>
    </div>
    <small>{blocked ? "One timer can run on a tracking leader." : active ? "Timer follows the simulation clock." :
      dirty ? "Apply edits before switching channels." : cursor?.stop ? "Timer " + cursor.stop + "." : "Enable the timer and output to start."}</small>
  </div>;
}
