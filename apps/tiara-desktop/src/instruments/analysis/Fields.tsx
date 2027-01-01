import { Rsx } from "../Rsx";
import { useState } from "react";
import { parseQuantity, quantity, readingText } from "../controls/units";
import type { Signal } from "./measurements";

export function formatted(value: number | undefined, unit: string)
{
  if (value === undefined || !Number.isFinite(value)) { return "—"; }
  if (unit === "°" || unit === "%") { return quantity(value, "", 6) + unit; }
  return readingText(value, unit);
}

export const name = (i: number) => i < 4 ? "CH" + (i + 1) : "Math" + (i - 3);

export function Source({ label, value, set, traces }: {
  label: string; value: number; set: (value: number) => void; traces?: (Signal | undefined)[];
})
{
  const options = Array.from({ length: traces ? 8 : 4 }, (_, i) => [name(i), i >= 4 && !traces?.[i]]);
  return <Rsx view="AnalysisSource" snapshot={{ label, value, options }}
    send={({ source }: { type: "SourceCommand"; source: number }) => set(source)} />;
}

export function Entry({ label, value, unit = "", set, accept }: {
  label: string; value: number; unit?: string; set: (value: number) => void; accept?: (value: number) => boolean;
})
{
  const [draft, edit] = useState<string>();
  const [invalid, warn] = useState(false);
  const suffix = unit === "%" ? "" : unit;
  function commit()
  {
    if (draft === undefined) { return; }
    const next = parseQuantity(draft, suffix);
    if (next === undefined || (accept && !accept(next))) { warn(true); return; }
    edit(undefined);
    warn(false);
    if (next !== value) { set(next); }
  }
  type EntryCommand = { type: "EditCommand"; value: string } | { type: "CommitCommand" | "CancelCommand" };
  function send(command: EntryCommand)
  {
    switch (command.type)
    {
      case "EditCommand": edit(command.value); warn(false); break;
      case "CancelCommand": edit(undefined); warn(false); break;
      case "CommitCommand": commit(); break;
    }
  }
  return <Rsx view="AnalysisEntry" snapshot={{ label: label + (unit === "%" ? " (%)" : ""),
    value: draft ?? quantity(value, suffix), invalid }} send={send} />;
}
