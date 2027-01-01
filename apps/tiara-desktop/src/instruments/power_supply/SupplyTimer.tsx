import { useState } from "react";
import { Rsx } from "../Rsx";
import { pageSize, type ScheduleCommand } from "./schedule";
import { readingText } from "../controls/units";
import { clockSeconds, pageDuration } from "../powerClock";
import type { SupplySettings, PowerControl, TimerProgram, TimerCursor, TimerGroup } from "../powerTypes";

const fields = ["volts", "currentLimit", "seconds"] as const;
type Row = Record<typeof fields[number], string>;
const row = ({ volts, currentLimit, seconds }: TimerGroup): Row =>
  ({ volts: String(volts), currentLimit: String(currentLimit), seconds: String(seconds) });
const toGroup = (r: Row): TimerGroup => ({ volts: Number(r.volts), currentLimit: Number(r.currentLimit), seconds: Number(r.seconds) });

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
  const visible = groups.slice(offset, offset + pageSize);
  function dispatch(command: ScheduleCommand) {
    switch (command.type) {
      case "ResizeCommand": return resize(command.value);
      case "CyclesCommand": return setCycles(command.value);
      case "ContinuousCommand": return loop(command.enabled);
      case "PageCommand": return setOffset(command.offset);
      case "ApplyCommand": return apply();
      case "EndCommand": if (command.value !== "on") { setEnd(command.value); } return;
      case "EditGroupCommand": return setRows(prev => prev.map((item, index) =>
        index === command.index ? { ...item, [command.field]: command.value } : item));
      case "ToggleCommand": return send({ timer: { channel, enabled: !active } });
    }
  }
  const status = blocked ? "One timer can run on a tracking leader." : active ? "Timer follows the simulation clock." :
    dirty ? "Apply edits before switching channels." : cursor?.stop ? "Timer " + cursor.stop + "." : "Enable the timer and output to start.";
  return <Rsx view="SupplySchedule" send={dispatch} snapshot={{
    delay: false, count, cycles, continuous, end, page, offset, total: rows.length, current, limit,
    active, blocked, disabled, dirty, error, status, clockSeconds, pageSize,
    duration: error ? "" : pageDuration(visible),
    volts: readingText(Math.max(...visible.map(g => g.volts)) || 1, "V"),
    amperes: readingText(Math.max(...visible.map(g => g.currentLimit)) || 1, "A"),
  }} />;
}
