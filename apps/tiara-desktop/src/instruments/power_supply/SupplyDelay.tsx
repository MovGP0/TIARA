import { useState } from "react";
import { Rsx } from "../Rsx";
import { pageSize, type ScheduleCommand } from "./schedule";
import { clockSeconds, pageDuration } from "../powerClock";
import type { Delay, DelayCondition, DelayCursor, PowerControl, SupplySettings } from "../powerTypes";
import "./supply-delay.css";

type Row = { enabled: boolean; seconds: string };
const units = { voltage: "V", current: "A", power: "W" };
const conditions = (["voltage", "current", "power"] as const).flatMap(quantity =>
  (["below", "above"] as const).map(comparison => ({ quantity, comparison })));
function key(condition?: Omit<DelayCondition, "value"> | null)
{
  return condition ? condition.quantity + "-" + condition.comparison : "";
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
  const visible = groups.slice(offset, offset + pageSize);
  function dispatch(command: ScheduleCommand) {
    switch (command.type) {
      case "ResizeCommand": return resize(command.value);
      case "CyclesCommand": return setCycles(command.value);
      case "ContinuousCommand": return loop(command.enabled);
      case "PageCommand": return setOffset(command.offset);
      case "ApplyCommand": return apply();
      case "EndCommand": return setEnd(command.value);
      case "AlternateCommand": return alternate(command.enabled);
      case "ConditionCommand": return setCondition(command.value);
      case "ThresholdCommand": return setValue(command.value);
      case "EditGroupCommand": return setRows(prev => prev.map((item, index) =>
        index !== command.index ? item : command.field === "enabled"
          ? { ...item, enabled: command.value === "on" } : { ...item, seconds: command.value }));
      case "ToggleCommand": return send({ delayer: { channel: selected + 1, enabled: !active } });
    }
  }
  return <Rsx view="SupplySchedule" send={dispatch} snapshot={{
    delay: true, count, cycles, continuous, end, page, offset, total: rows.length, current, limit: max,
    active, blocked, disabled, dirty, error, status: status(cursor, dirty, blocked), clockSeconds, pageSize,
    duration: error ? "" : pageDuration(visible), condition, value, unit: rule && units[rule.quantity],
  }} />;
}
