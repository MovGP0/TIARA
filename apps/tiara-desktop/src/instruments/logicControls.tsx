import { useMemo, useState } from "react";
import type { Snapshot } from "../types";
import { connections } from "./InstrumentLeads";
import { useUnit } from "./DeviceContext";
import type { Channel, Terminal } from "./types";

export const logicMode = { type: "digital", endSeconds: 1e-6, ideal: true } as const;

export function useLogicProbes(sheet: Snapshot, voltage = false, clocks = false)
{
  const nodes = useMemo(() => connections(sheet), [sheet]);
  const [logicPatch, connectLogic] = useState<(Terminal | undefined)[]>(() => Array(clocks ? 18 : 16).fill(undefined));
  const [voltagePatch, connectVoltage] = useState<(Terminal | undefined)[]>(() => Array(18).fill(undefined));
  const [patch, connect] = clocks && voltage ? [voltagePatch, connectVoltage] as const : [logicPatch, connectLogic] as const;
  const unit = useUnit();
  const leads = [...patch];
  unit?.part.pins.forEach(({ name }, index) =>
  {
    leads[index] = unit.connected[index] ? { type: "pin", value: { part: unit.part.id, name } } : undefined;
  });
  const channels: Channel[] = [];
  leads.forEach((terminal, i) =>
  {
    if (terminal)
    {
      channels.push({ number: i + 1, port: voltage
        ? { type: "voltage", leads: [terminal, { type: "ground" }] }
        : { type: "logic", terminal } });
    }
  });
  function input(index: number, targets?: { terminal: Terminal; name: string }[])
  {
    const label = index < 16 ? "D" + index : "C" + (index - 16);
    if (unit && index < unit.part.pins.length) { return <span className="vi-port">{label} · {leads[index] ? "Connected" : "Open"}</span>; }
    const choices = targets ?? [...nodes.values()].filter(node => node.terminal.type !== "ground")
      .map(node => ({ terminal: node.terminal, name: node.label }));
    const current = JSON.stringify(leads[index]) ?? "";
    return <label>{label} {targets || clocks ? "output" : "probe"}
      <select value={current} onChange={event =>
      {
        const terminal = choices.find(item => JSON.stringify(item.terminal) === event.target.value)?.terminal;
        connect(patch.map((prior, i) => i === index ? terminal : prior));
      }}>
        <option value="">Disconnected</option>
        {current && !choices.some(item => JSON.stringify(item.terminal) === current) &&
          <option value={current} disabled>Unavailable</option>}
        {choices.map(({ name, terminal }) => <option key={JSON.stringify(terminal)} value={JSON.stringify(terminal)}>{name}</option>)}
      </select>
    </label>;
  }
  return { channels, input };
}

export function LogicWord({ label, bits, length, wildcard, allowEmpty, change }: {
  label: string; bits: string; length: number; wildcard?: boolean; allowEmpty?: boolean; change: (bits: string) => void;
})
{
  const [draft, setDraft] = useState<string>();
  const text = draft ?? bits;
  const allWild = wildcard && !allowEmpty && /^-+$/.test(text);
  const valid = !allWild && text.length === length && (wildcard ? /^[01XZ-]+$/ : /^[01XZ]+$/).test(text);
  function commit()
  {
    if (valid && draft !== undefined) { setDraft(undefined); change(text); }
  }
  return <label className="logic-word">{label}
    <input value={text} spellCheck={false} aria-invalid={!valid} onBlur={commit}
      onChange={event => setDraft(event.target.value.toUpperCase())} onKeyDown={event =>
      {
        if (event.key === "Escape") { setDraft(undefined); }
        if (event.key === "Enter") { commit(); }
      }} />
    {allWild ? <span role="alert">Set at least one lane to 0, 1, X or Z.</span> :
      !valid && <span role="alert">Enter {length} symbols from 0, 1, X, Z{wildcard && " or -"}.</span>}
  </label>;
}
