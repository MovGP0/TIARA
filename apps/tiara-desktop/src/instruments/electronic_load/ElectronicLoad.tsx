import { useId, type ReactNode } from "react";
import { Rsx } from "../Rsx";
import type { LoadSettings, Power, PowerControl } from "../powerTypes";
import { clockSeconds } from "../powerClock";
import { FactorySound } from "./LoadFactory";
import { LoadWaveform } from "./LoadWaveform";
import "../controls/controls.css";
import "./load.css";

export function ElectronicLoad({ settings, panel, send, connected, missingSense, legacy, leads, sense, clock, error }: {
  settings: LoadSettings; panel?: Power; send: (action: PowerControl) => Promise<void>;
  connected: boolean; missingSense: boolean; legacy: boolean;
  leads: ReactNode; sense: ReactNode; clock: ReactNode; error: ReactNode;
}) {
  const id = useId();
  return <Rsx view="ElectronicLoad" send={send} snapshot={{
    id, settings, connected, missingSense, legacy, clockSeconds,
    panel: panel && { enabled: panel.enabled, short: panel.short, readings: panel.readings, program: panel.program, test: panel.test },
  }} slots={{ leads, sense, clock, error,
    passSound: <FactorySound frequency={880} />,
    failSound: <FactorySound frequency={220} />,
    waveform: panel && <LoadWaveform waveform={panel.waveform} settings={settings} display={display => send({ display })} />,
  }} />;
}
