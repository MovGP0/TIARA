import { useEffect, useRef, useState } from "react";
import type { LcrControl, LcrPanel } from "./lcrTypes";
import { Rsx } from "./Rsx";

export function LcrLimits({ panel, apply, cancel }: {
  panel: LcrPanel; apply: (command: LcrControl) => void; cancel: () => void;
})
{
  const current = panel.comparison?.type === "limits" ? panel.comparison.value : panel.profile.preferredLimit;
  const [slot, choose] = useState((current?.type === "user" ? 16 : 0) + (current?.value ?? 1));
  const [draft, edit] = useState<{ low: string; high: string } | null>(null);
  const number = slot > 16 ? slot - 16 : slot;
  const stored = (slot > 16 ? panel.profile.limits : panel.factory)[number - 1];
  const low = draft?.low ?? String(stored.low);
  const high = draft?.high ?? String(stored.high);
  const valid = [low, high].every(text => /^\d+$/.test(text)) && +low <= +high && +high <= 19999;
  // Measurements continue every 100 ms. Only a change to the selection
  // or counts should restart the three-second confirmation interval.
  const confirm = useRef(() => {});
  confirm.current = () =>
  {
    if (valid) { apply(slot > 16 ? { type: "user", number, limits: { low: +low, high: +high } } : { type: "factory", number }); }
  };
  useEffect(() =>
  {
    if (!valid) { return; }
    const timer = setTimeout(() => confirm.current(), 3000);
    return () => clearTimeout(timer);
  }, [slot, low, high, valid]);
  type LimitsCommand = { Select: string } | { Low: string } | { High: string } | "Confirm" | "Cancel";
  return <Rsx view="LcrLimits" snapshot={{ slot, low, high, valid }} send={(command: LimitsCommand) => {
    if (command === "Confirm") { confirm.current(); }
    else if (command === "Cancel") { cancel(); }
    else if ("Select" in command) { choose(Number(command.Select)); edit(null); }
    else { edit("Low" in command ? { low: command.Low, high } : { low, high: command.High }); }
  }} />;
}
