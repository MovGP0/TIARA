import { createContext, useContext, useEffect, useMemo, useState } from "react";
import type { ReactNode } from "react";
import type { LcrControl } from "./lcrTypes";
import type { ScopeControl } from "./scopeTypes";
import type { GeneratorKey } from "./generatorTypes";
import type { PowerControl } from "./powerTypes";
import type { BenchControl } from "./benchTypes";
import { InstrumentSessions, StreamCommand } from "../wasm.ts";
import { InstrumentStream } from "./stream";
import { useUnit } from "./DeviceContext";
import type { InstrumentPort, QuickControl, Settings, StatisticsControl, View } from "./types";

const Context = createContext<{ sessions: InstrumentSessions; owner?: string } | null>(null);

export function InstrumentProvider({ owner, port, children }:
  { owner?: string; port: InstrumentPort; children: ReactNode })
{
  const sessions = useMemo(() => new InstrumentSessions(
    (id: string, released: () => void) => new InstrumentStream(id, port, released)), [port]);
  const value = useMemo(() => ({ sessions, owner }), [sessions, owner]);
  return <Context.Provider value={value}>{children}</Context.Provider>;
}

/** Menu panels are temporary. Schematic instruments belong to the sheet. */
export function useInstrument(settings: Settings): View
{
  return useControlledInstrument(settings).view;
}

export function useControlledInstrument(settings: Settings)
{
  const context = useContext(Context);
  if (!context) { throw new Error("Instrument panels require an InstrumentProvider."); }
  const { sessions, owner } = context;
  const [temporary] = useState(() => Symbol("instrument"));
  const runtime = useUnit()?.runtime;
  const key = runtime?.key ?? temporary;
  const [current, setCurrent] = useState<{ owner: string | undefined; settings: string; view: View }>();
  const signature = JSON.stringify(settings);
  useEffect(() => () => sessions.detach(owner, runtime, key), [sessions, owner, key, runtime]);
  useEffect(() =>
  {
    sessions.attach(owner, runtime, key, settings,
      (view: View) => setCurrent({ owner, settings: signature, view }));
  }, [sessions, owner, key, signature, runtime]);
  const view: View = InstrumentSessions.select(owner, signature, current);
  const stream = (command: StreamCommand): InstrumentStream => sessions.control(owner, command);
  return {
    view,
    press: (channel: number, control: LcrControl) => stream(StreamCommand.Lcr).press(key, channel, control),
    triggerMeter: (arm: boolean) => stream(StreamCommand.Trigger).triggerMeter(key, arm),
    statistics: (control: StatisticsControl) => stream(StreamCommand.Statistics).statistics(key, control),
    quickStatistics: (channel: number, control: QuickControl) =>
      stream(StreamCommand.QuickStatistics).quickStatistics(key, channel, control),
    hold: (channel: number, value: boolean) => stream(StreamCommand.Hold).hold(key, channel, value),
    scope: (control: ScopeControl) => stream(StreamCommand.Scope).scope(key, control),
    generator: (control: GeneratorKey) => stream(StreamCommand.Generator).generator(key, control),
    power: (control: PowerControl) => stream(StreamCommand.Power).power(key, control),
    bench: (control: BenchControl) => stream(StreamCommand.Bench).bench(key, control),
  };
}
