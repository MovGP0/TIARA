import { Rsx } from "../Rsx";
import { useState, useSyncExternalStore } from "react";
import { multimeterCharacteristics } from "../../bridge";
import { useUnit } from "../DeviceContext";
import { axes, CharacteristicSession, preset, type Device, type Draft, type Mode } from "../characteristics";
import { CharacteristicPlot } from "./CharacteristicPlot";
import "./curve-tracer.css";

const modes: Record<Mode, string> = {
  diode: "Diode I–V", input: "Input · IB vs VBE", output: "Output · IC vs VCE", transfer: "Transfer · IC vs VBE",
};

export function useCharacteristicSession()
{
  const runtime = useUnit()?.runtime;
  const [fallback] = useState(() => new CharacteristicSession());
  return runtime ? (runtime.characteristics ??= new CharacteristicSession()) : fallback;
}

export function CurveTracer({ session, back }: { session: CharacteristicSession; back: () => void })
{
  const { draft, capture, busy, error } = useSyncExternalStore(session.subscribe, session.snapshot);
  const { device, mode } = draft;
  const diode = device === "diode";
  const changeDevice = (next: Device) =>
  {
    if (device === next) { return; }
    const nextMode = next === "diode" ? "diode" : diode ? "output" : mode;
    const updated = preset(next, nextMode, !diode && next !== "diode" ? draft : undefined);
    session.edit({ ...updated, temperaturesC: draft.temperaturesC, points: draft.points });
  };
  type TraceCommand = { type: "BackCommand" | "MeasureCommand" } | { type: "DeviceCommand"; device: Device }
    | { type: "CharacteristicCommand"; mode: Mode }
    | { type: "FieldCommand"; field: Exclude<keyof Draft, "device" | "mode">; value: string };
  function send(command: TraceCommand)
  {
    switch (command.type)
    {
      case "BackCommand": back(); break;
      case "MeasureCommand": void session.measure(multimeterCharacteristics); break;
      case "DeviceCommand": changeDevice(command.device); break;
      case "CharacteristicCommand": session.edit(preset(device, command.mode, draft)); break;
      case "FieldCommand": session.edit({ ...draft, [command.field]: command.value }); break;
    }
  }
  return <Rsx view="CurveTracer" snapshot={{ draft, error, busy, captured: !!capture, axis: axes[mode].x, modes }}
    send={send} slots={{ plot: capture && <CharacteristicPlot capture={capture} /> }} />;
}
