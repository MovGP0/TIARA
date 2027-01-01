import { Rsx } from "../Rsx";
import { useState, useSyncExternalStore } from "react";
import { multimeterCharacteristics } from "../../bridge";
import { useUnit } from "../DeviceContext";
import { CharacteristicSession, type Draft } from "../characteristics";
import { CharacteristicPlot } from "./CharacteristicPlot";
import "./curve-tracer.css";

export function useCharacteristicSession()
{
  const runtime = useUnit()?.runtime;
  const [fallback] = useState(() => new CharacteristicSession());
  return runtime ? (runtime.characteristics ??= new CharacteristicSession()) : fallback;
}

export function CurveTracer({ session, back }: { session: CharacteristicSession; back: () => void })
{
  const { draft, capture, busy, error } = useSyncExternalStore(session.subscribe, session.snapshot);
  type TraceCommand = { type: "BackCommand" | "MeasureCommand" } | { type: "EditCommand"; draft: Draft };
  function send(command: TraceCommand)
  {
    switch (command.type)
    {
      case "BackCommand": back(); break;
      case "MeasureCommand": void session.measure(multimeterCharacteristics); break;
      case "EditCommand": session.edit(command.draft); break;
    }
  }
  return <Rsx view="CurveTracer" snapshot={{ draft, error, busy, captured: !!capture }}
    send={send} slots={{ plot: capture && <CharacteristicPlot capture={capture} /> }} />;
}
