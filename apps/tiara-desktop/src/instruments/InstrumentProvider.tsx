import { createContext, useContext, useEffect, useMemo, useState } from "react";
import type { ReactNode } from "react";
import type { LcrControl } from "./lcrTypes";
import type { ScopeControl } from "./scopeTypes";
import type { GeneratorControl } from "./generatorTypes";
import type { PowerControl } from "./powerTypes";
import type { BenchControl } from "./benchTypes";
import { InstrumentStream } from "./stream";
import { useUnit } from "./DeviceContext";
import type { InstrumentPort, QuickControl, Settings, StatisticsControl, View } from "./types";

class Sessions
{
  private readonly streams = new Map<string, InstrumentStream>();
  private readonly port: InstrumentPort;

  constructor(port: InstrumentPort) { this.port = port; }

  get(owner: string)
  {
    let stream = this.streams.get(owner);
    if (!stream)
    {
      stream = new InstrumentStream(owner, this.port, () => this.streams.delete(owner));
      this.streams.set(owner, stream);
    }
    return stream;
  }
}

const Context = createContext<{ sessions: Sessions; owner?: string } | null>(null);

export function InstrumentProvider({ owner, port, children }:
  { owner?: string; port: InstrumentPort; children: ReactNode })
{
  const sessions = useMemo(() => new Sessions(port), [port]);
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
  const [current, setCurrent] = useState<{ owner: string; settings: string; view: View }>();
  const signature = JSON.stringify(settings);
  useEffect(() =>
  {
    if (!owner) { return; }
    const stream = sessions.get(owner);
    return () => runtime ? runtime.detach() : stream.remove(key);
  }, [sessions, owner, key, runtime]);
  useEffect(() =>
  {
    if (!owner) { return; }
    const stream = sessions.get(owner);
    const receive = (view: View) => setCurrent({ owner, settings: signature, view });
    if (runtime) { runtime.attach(stream, settings, receive); }
    else { stream.set(key, settings, receive); }
  }, [sessions, owner, key, signature, runtime]);
  const view: View = !owner ? { state: "disconnected" } :
    current?.owner === owner && current.settings === signature ? current.view : { state: "connecting" };
  const press = (channel: number, control: LcrControl) =>
  {
    if (!owner) { throw new Error("Meter disconnected."); }
    return sessions.get(owner).press(key, channel, control);
  };
  const triggerMeter = (arm: boolean) =>
  {
    if (!owner) { throw new Error("Meter disconnected."); }
    return sessions.get(owner).triggerMeter(key, arm);
  };
  const statistics = (control: StatisticsControl) =>
  {
    if (!owner) { throw new Error("Meter disconnected."); }
    return sessions.get(owner).statistics(key, control);
  };
  const quickStatistics = (channel: number, control: QuickControl) =>
  {
    if (!owner) { throw new Error("Meter disconnected."); }
    return sessions.get(owner).quickStatistics(key, channel, control);
  };
  const hold = (channel: number, value: boolean) =>
  {
    if (!owner) { throw new Error("Meter disconnected."); }
    return sessions.get(owner).hold(key, channel, value);
  };
  const scope = (control: ScopeControl) =>
  {
    if (!owner) { throw new Error("Oscilloscope disconnected."); }
    return sessions.get(owner).scope(key, control);
  };
  const generator = (control: GeneratorControl) =>
  {
    if (!owner) { throw new Error("Function generator disconnected."); }
    return sessions.get(owner).generator(key, control);
  };
  const power = (control: PowerControl) =>
  {
    if (!owner) { throw new Error("Instrument disconnected."); }
    return sessions.get(owner).power(key, control);
  };
  const bench = (control: BenchControl) =>
  {
    if (!owner) { throw new Error("Instrument disconnected."); }
    return sessions.get(owner).bench(key, control);
  };
  return { view, press, hold, statistics, quickStatistics, triggerMeter, scope, generator, power, bench };
}
