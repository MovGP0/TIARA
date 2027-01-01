import { Dial } from "../controls/Dial";
import { readingText } from "../controls/units";
import { benchPanel, useVoltagePorts, type PanelProps } from "../BenchPanel";
import { useBench } from "../useBench";
import { useUnit } from "../DeviceContext";
import { Rsx } from "../Rsx";
import type { RFSettings } from "../rfTypes";
import { RFModulation } from "./modulation";
import { RFSweep } from "./sweep";
import { RFLevel, nominalText } from "./level";
import "./rf-panel.css";

type RfCommand = { type: "output" | "lfOutput" | "restart" | "reset" | "retry" | "toggleModulation" }
  | { type: "modulation"; value: RFSettings["modulation"] } | { type: "square"; value: boolean };

function Source({ sheet, prefs }: PanelProps<"rf">) {
  const legacy = useUnit()?.part.pins.length === 2;
  const { port, channels } = useVoltagePorts(sheet, legacy ? 1 : 2);
  const rfWired = channels.some(c => c.number === 1);
  const lfWired = channels.some(c => c.number === 2);
  const { panel, settings, change, send, error, retry, view } = useBench("rf", sheet, prefs, { type: "waveform" }, channels);
  const { frequencyHz, levelDbm, modulation, modulationEnabled, sweep } = settings;
  const enabled = !!panel?.enabled;
  const lfEnabled = !!panel?.lfEnabled;
  const lf = settings.lf ?? { waveform: "sine", frequencyHz: 1000, volts: 1 };
  const carrier = panel?.enabled ? panel.frequencyHz : frequencyHz;
  const activeLevel = enabled && sweep ? panel?.levelDbm ?? levelDbm : levelDbm;
  const power = 1e-3 * 10 ** (activeLevel / 10);

  function dispatch(command: RfCommand) {
    switch (command.type) {
      case "output": return send({ output: !enabled });
      case "lfOutput": return send({ lfOutput: !lfEnabled });
      case "restart": return send("sync");
      case "reset": return send("reset");
      case "retry": return retry();
      case "toggleModulation": return change({ modulationEnabled: !modulationEnabled });
      case "modulation": return change({ modulation: command.value });
      case "square": return change({ lf: { ...lf, waveform: command.value ? "square" : "sine" } });
    }
  }

  return <Rsx view="RfGenerator" send={dispatch} snapshot={{
    disabled: !panel, rfWired, lfWired, enabled, lfEnabled, legacy, square: lf.waveform === "square",
    carrier: carrier === null ? null : readingText(carrier, "Hz"), nominal: nominalText(settings.level, activeLevel),
    rms: readingText(Math.sqrt(50 * power), "V"), modulation, modulationEnabled, corrected: !!settings.level?.enabled,
    sweep, point: panel?.point, error, retry: view.state === "error",
  }} slots={{
    carrier: <Dial label="Carrier" unit="Hz" min={9e3} max={1.5e9} value={frequencyHz} disabled={!panel}
      logarithmic coarse={2} fine={1.01} onChange={frequencyHz => change({ frequencyHz })} />,
    level: <RFLevel settings={settings} disabled={!panel} change={change} />,
    modulation: <RFModulation settings={settings} disabled={!panel} status={panel?.pulse} change={change}
      event={event => send({ event })} />,
    sweep: <RFSweep settings={settings} disabled={!panel} point={enabled ? panel?.point : null} change={change}
      scan={panel?.scan} event={scan => send({ scan })} />,
    port: port(0, "RF out", false),
    lfFrequency: <Dial label="LF frequency" unit="Hz" min={0} max={lf.waveform === "sine" ? 200000 : 20000}
      value={lf.frequencyHz} disabled={!panel} coarse={100} fine={1}
      onChange={frequencyHz => change({ lf: { ...lf, frequencyHz } })} />,
    lfLevel: <Dial label={lf.frequencyHz === 0 ? "LF DC" : "LF peak"} unit="V" min={lf.frequencyHz === 0 ? -3 : 0}
      max={3} value={lf.volts} disabled={!panel} coarse={0.1} fine={0.01}
      onChange={volts => change({ lf: { ...lf, volts } })} />,
    lfPort: legacy ? null : port(1, "LF out", false, "LF return"),
  }} />;
}

export const RFPanel = benchPanel("rf", "RF signal generator", "DSG815 · 1.5 GHz", Source);
