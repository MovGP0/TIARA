import { createContext, useContext, useEffect, useMemo, useState } from "react";
import type { ReactNode } from "react";
import type { LcrControl } from "./lcrTypes";
import type { ScopeControl } from "./scopeTypes";
import type { GeneratorControl } from "./generatorTypes";
import type { PowerControl } from "./powerTypes";
import type { BenchControl } from "./benchTypes";
import { InstrumentStream } from "./stream";
import type { InstrumentPort, Settings, View } from "./types";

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

/** Each mounted panel has its own identity, even with identical settings. */
export function useInstrument(settings: Settings): View
{
  return useControlledInstrument(settings).view;
}

export function useControlledInstrument(settings: Settings)
{
  const context = useContext(Context);
  if (!context) { throw new Error("Instrument panels require an InstrumentProvider."); }
  const { sessions, owner } = context;
  const [key] = useState(() => Symbol("instrument"));
  const [current, setCurrent] = useState<{ owner: string; settings: string; view: View }>();
  const signature = JSON.stringify(settings);
  useEffect(() =>
  {
    if (!owner) { return; }
    const stream = sessions.get(owner);
    return () => stream.remove(key);
  }, [sessions, owner, key]);
  useEffect(() =>
  {
    if (!owner) { return; }
    sessions.get(owner).set(key, settings, view => setCurrent({ owner, settings: signature, view }));
  }, [sessions, owner, key, signature]);
  const view: View = !owner ? { state: "disconnected" } :
    current?.owner === owner && current.settings === signature ? current.view : { state: "connecting" };
  const press = (channel: number, control: LcrControl) =>
  {
    if (!owner) { throw new Error("Meter disconnected."); }
    return sessions.get(owner).press(key, channel, control);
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
  return { view, press, hold, scope, generator, power, bench };
}
