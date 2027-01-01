import { useEffect, useRef, useState } from "react";
import type { DigitalChanges, DigitalPage } from "./bridge";
import { Rsx } from "./instruments/Rsx";
import { logicDisplay, pulseLevels } from "./pulseLevels";
import type { Point, PulseLevel, Snapshot } from "./types";

export interface LogicMarker { net: number; at: Point; name: string; level: PulseLevel }

const levels = pulseLevels.map(level => ({ level, ...logicDisplay[level] }));

type StepsEvent =
  | { type: "page"; id: number; page: DigitalPage }
  | { type: "failed"; id: number };

type StepsCommand =
  | { type: "publish"; markers: LogicMarker[]; reset: boolean }
  | { type: "request"; id: number; changes: DigitalChanges; tick: number; ideal: boolean }
  | { type: "close" };

interface Session {
  source: Snapshot;
  event: StepsEvent;
  markers?: LogicMarker[];
}

export function useDigitalSteps(source: Snapshot, enabled: boolean,
  request: (owner: string, changes: DigitalChanges, startPs: number, ideal: boolean) => Promise<DigitalPage>, report: (message: string) => void)
{
  const [session, setSession] = useState<Session | null>(null);
  const current = session?.source === source ? session : null;
  const generation = useRef(0);

  useEffect(() => {
    setSession(previous => previous?.source === source ? previous : null);
    return () => { generation.current++; };
  }, [source]);

  function close() {
    generation.current++;
    setSession(null);
  }

  async function start() {
    if (current) { close(); return; }
    if (!source.interactiveOwner) { return; }
    const token = ++generation.current;
    report("");
    try {
      const page = await request(source.interactiveOwner, {}, 0, false);
      if (token === generation.current) { setSession({ source, event: { type: "page", id: 0, page } }); }
    } catch (reason) {
      if (token === generation.current) { report(String(reason)); }
    }
  }

  async function dispatch(command: StepsCommand) {
    if (!current || !source.interactiveOwner) { return; }
    const token = generation.current;
    function receive(event: StepsEvent) {
      if (token === generation.current) {
        setSession(previous => previous?.source === source ? { ...previous, event } : previous);
      }
    }
    switch (command.type) {
      case "close": return close();
      case "publish": {
        if (command.reset) { report(""); }
        setSession(previous => previous?.source === source ? { ...previous, markers: command.markers } : previous);
        return;
      }
      case "request": {
        report("");
        const { id, changes, tick, ideal } = command;
        try {
          const page = await request(source.interactiveOwner, changes, tick, ideal);
          receive({ type: "page", id, page });
        } catch (reason) {
          receive({ type: "failed", id });
          if (token === generation.current) { report(String(reason)); }
        }
      }
    }
  }

  const panel = current && <Rsx view="DigitalSteps" snapshot={{ enabled, levels, event: current.event }} send={dispatch} />;
  return { start, markers: current?.markers, panel };
}
