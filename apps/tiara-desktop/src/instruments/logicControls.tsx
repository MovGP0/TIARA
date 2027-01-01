import { Rsx } from "./Rsx";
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
    const fixed = !!unit && index < unit.part.pins.length;
    const choices = targets ?? [...nodes.values()].filter(node => node.terminal.type !== "ground")
      .map(node => ({ terminal: node.terminal, name: node.label }));
    type LogicCommand = { Connect: string };
    return <Rsx view="LogicLead" snapshot={{ index, fixed, output: !!targets || clocks,
      current: JSON.stringify(leads[index]) ?? "",
      choices: fixed ? [] : choices.map(({ terminal, name }) => [JSON.stringify(terminal), name]) }}
      send={(c: LogicCommand) => {
        const terminal = choices.find(item => JSON.stringify(item.terminal) === c.Connect)?.terminal;
        connect(previous => previous.map((prior, i) => i === index ? terminal : prior));
      }} />;
  }
  return { channels, input };
}
