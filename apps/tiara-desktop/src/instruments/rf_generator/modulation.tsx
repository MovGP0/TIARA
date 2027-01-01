import { Dial } from "../controls/Dial";
import { Rsx } from "../Rsx";
import { RFTrain } from "./train";
import type { RFAnalog, RFEvent, RFPulse, RFPulseStatus, RFSettings, RFWave } from "../rfTypes";

interface ModProps
{
  settings: RFSettings;
  disabled: boolean;
  status?: RFPulseStatus | null;
  event: (event: RFEvent) => void;
  change: (patch: Partial<RFSettings>) => void;
}

const pulseDefaults: RFPulse = { external: false, periodSeconds: 100e-6, widthSeconds: 50e-6, trigger: "auto",
  delaySeconds: 10e-9, inverse: false, output: false };

function PulseControls({ settings, disabled, status, event, change }: ModProps)
{
  const pulse = settings.pulse ?? pulseDefaults;
  const { external, output } = pulse;
  const update = (patch: Partial<RFPulse>) => change({ pulse: { ...pulse, ...patch } });
  const locked = disabled || external;
  const singleLocked = locked || !!settings.train?.enabled;
  const inactive = disabled || !settings.modulationEnabled;
  type PulseCommand = { type: "source"; value: "external" | "internal" } | { type: "trigger"; value: RFPulse["trigger"] }
    | { type: "inverse"; value: "inverse" | "normal" } | { type: "output" | "pulseIn" | "triggerIn" | "key" | "bus" };
  function dispatch(command: PulseCommand) {
    switch (command.type) {
      case "source": return update({ external: command.value === "external" });
      case "trigger": return update({ trigger: command.value });
      case "inverse": return update({ inverse: command.value === "inverse" });
      case "output": return update({ output: !output });
      case "pulseIn": return event({ pulseIn: !status?.pulseIn });
      case "triggerIn": return event({ triggerIn: !status?.triggerIn });
      case "key": case "bus": return event(command.type);
    }
  }
  return <Rsx view="RfPulse" send={dispatch} snapshot={{
    ...pulse, disabled, inactive, status,
    duty: external || settings.train?.enabled ? null : Number((100 * pulse.widthSeconds / pulse.periodSeconds).toPrecision(6)),
  }} slots={{
    train: <RFTrain train={settings.train} disabled={locked} change={train => change({ train })} />,
    period: <Dial label="Period" value={pulse.periodSeconds} min={40e-9} max={170} disabled={singleLocked}
        logarithmic unit="s" coarse={2} fine={1.01} onChange={periodSeconds => update({ periodSeconds })} />,
    width: <Dial label="Width" value={pulse.widthSeconds} min={10e-9} max={Number((pulse.periodSeconds - 10e-9).toPrecision(14))}
        disabled={singleLocked} logarithmic unit="s" coarse={2} fine={1.01} onChange={widthSeconds => update({ widthSeconds })} />,
    delay: <Dial label="Trigger delay" disabled={disabled} min={10e-9} max={170} value={pulse.delaySeconds}
        logarithmic unit="s" coarse={2} fine={1.01} onChange={delaySeconds => update({ delaySeconds })} />,
  }} />;
}

type AnalogCommand = { type: "source"; value: "external" | "internal" }
  | { type: "wave" | "input"; value: RFWave } | { type: "coupling"; value: "ac" | "dc" };

export function RFModulation(props: ModProps)
{
  const { settings, change, disabled } = props;
  if (settings.modulation === "pulse") { return <PulseControls {...props} />; }
  const analog: RFAnalog = settings.analog ?? { waveform: "sine", external: null };
  const { waveform, external } = analog;
  const update = (patch: Partial<NonNullable<RFAnalog["external"]>>) =>
    external && change({ analog: { ...analog, external: { ...external, ...patch } } });
  function dispatch(command: AnalogCommand) {
    switch (command.type) {
      case "source": return change({ analog: { ...analog, external: command.value === "internal" ? null :
        { waveform: "sine", frequencyHz: 1000, voltsPp: 0.5, offsetVolts: 0, coupling: "ac" } } });
      case "wave": return change({ analog: { ...analog, waveform: command.value },
        modulationHz: command.value === "square" ? Math.min(20e3, settings.modulationHz) : settings.modulationHz });
      case "input": return update({ waveform: command.value });
      case "coupling": return update({ coupling: command.value });
    }
  }
  return <Rsx view="RfAnalog" send={dispatch} snapshot={{ disabled, waveform, external }} slots={{
    rate: <Dial label="Modulation rate" unit="Hz" min={10} max={waveform === "sine" ? 100e3 : 20e3}
        value={settings.modulationHz} disabled={disabled || !!external}
        logarithmic coarse={2} fine={1.01} onChange={modulationHz => change({ modulationHz })} />,
    deviation: settings.modulation === "am" ? <Dial label="Depth (%)" unit="" min={0} max={100} value={settings.depthPercent}
        disabled={disabled} coarse={5} fine={0.1} onChange={depthPercent => change({ depthPercent })} /> :
      settings.modulation === "fm" ? <Dial label="Deviation" unit="Hz" min={0} max={1e8} value={settings.deviationHz}
        disabled={disabled} coarse={1000} fine={1} onChange={deviationHz => change({ deviationHz })} /> :
      <Dial label="Deviation (°)" unit="" min={0} max={360} value={settings.phaseDegrees}
        disabled={disabled} coarse={5} fine={0.1} onChange={phaseDegrees => change({ phaseDegrees })} />,
    inputRate: external && <Dial label="Input rate" unit="Hz" min={1} max={1e6} disabled={disabled} value={external.frequencyHz}
          logarithmic coarse={2} fine={1.01} onChange={frequencyHz => update({ frequencyHz })} />,
    inputLevel: external && <Dial label="Input peak-to-peak" unit="V" min={0} max={1} disabled={disabled} value={external.voltsPp}
          coarse={0.1} fine={0.01} onChange={voltsPp => update({ voltsPp })} />,
    inputBias: external && <Dial label="Input bias" unit="V" min={-0.5} max={0.5} disabled={disabled} value={external.offsetVolts}
          coarse={0.1} fine={0.01} onChange={offsetVolts => update({ offsetVolts })} />,
  }} />;
}
