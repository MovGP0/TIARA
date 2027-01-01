import { useState } from "react";
import { Rsx } from "./Rsx";
import { readingText } from "./controls/units";
import { useControlledInstrument } from "./InstrumentProvider";
import type { MeterSettings } from "./preferenceTypes";
import type { Port, QuickMeter } from "./types";

type MeterCommand = "Dc" | "AcRms" | "TotalRms" | "Frequency" | "Ideal" | "Realistic"
  | "Retry" | "Clear" | "Cycle" | "Hold" | "Resume";

type Props = MeterSettings & {
  device: QuickMeter["device"]; port: Port; saving: boolean; retry: () => void;
  select: (mode: MeterSettings["mode"]) => void; input: (ideal: boolean) => void;
};

// Keep acquisition in the original tab session. The renderer owns only the children of root.
export default function Meter({ device, port, mode, saving, retry, select, input }: Props) {
  const { view, hold, quickStatistics } = useControlledInstrument({ mode: { type: "waveform" }, frames: 1, stepPs: 1,
    channels: [{ number: 0, port }] });
  const [error, report] = useState("");
  const sample = view.state === "live" && view.measurements.find(item => item.channel === 0);
  const meter = sample && sample.type === device ? sample : null;
  const reading = meter?.reading;
  const present = reading?.type === "frequency" ? reading.hertz : reading?.type === "value"
    ? "volts" in reading ? reading.volts : reading.amperes : undefined;
  const stats = meter?.statistics;
  const value = stats && stats.selected !== "present" ? stats[stats.selected] : present;
  const voltage = device === "voltmeter";
  const unit = mode === "frequency" ? "Hz" : voltage ? "V" : "A";
  const snapshot = { mode, saving, error,
    ideal: port.type === "schematicVoltmeter" && !!port.settings.ideal,
    reading: view.state === "error" || (view.state === "live" && !meter)
      ? { state: "error", message: view.state === "error" ? view.message : "Missing " + device + " reading." }
      : reading?.type === "open" ? { state: "open" }
      : { state: "sample", held: !!meter?.held, present: present !== undefined,
          output: value === undefined ? "—" : readingText(value, unit), statistics: stats },
  };

  function dispatch(command: MeterCommand) {
    switch (command) {
      case "Dc": return select("dc");
      case "AcRms": return select("acRms");
      case "TotalRms": return select("totalRms");
      case "Frequency": return select("frequency");
      case "Ideal": return input(true);
      case "Realistic": return input(false);
      case "Retry": return retry();
      case "Clear": case "Cycle": case "Hold": case "Resume": {
        report("");
        const request = command === "Hold" || command === "Resume"
          ? hold(0, command === "Hold")
          : quickStatistics(0, command === "Clear" ? "clear" : "cycle");
        void request.catch(reason => report(reason instanceof Error ? reason.message : String(reason)));
      }
    }
  }

  return <Rsx view={voltage ? "Voltmeter" : "Ammeter"} snapshot={snapshot} send={dispatch} />;
}
