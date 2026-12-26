import { Dial } from "./controls/Dial";
import { PanelKey } from "./controls/PanelControls";
import { TraceLabel } from "./controls/PanelControls";
import type { LoadSettings, SupplyChannel } from "./powerTypes";

interface Threshold
{
  label: string;
  unit: string;
  value: number | null;
  min: number;
  max: number;
  change: (value: number | null) => void;
  disabled: boolean;
}

function Protection({ label, unit, value, min, max, change, disabled }: Threshold)
{
  return <div className="power-threshold">
    <PanelKey pressed={value !== null} onPress={() => change(value === null ? max : null)}>{label}</PanelKey>
    {value !== null && <Dial label={label + " limit"} unit={unit} min={min} max={max} value={value}
      disabled={disabled} coarse={max >= 10 ? 1 : 0.1} fine={0.001} onChange={change} />}
  </div>;
}

export function SupplyControls({ channel, selected, disabled, lockVoltage, change }: {
  channel: SupplyChannel; selected: number; disabled: boolean; lockVoltage: boolean; change: (patch: Partial<SupplyChannel>) => void;
})
{
  const maximum = selected === 2 ? 5 : 30;
  return <fieldset disabled={disabled}>
    <TraceLabel channel={selected === 0 ? "ch1" : selected === 1 ? "ch2" : "ch3"}>
      CH{selected + 1} · {maximum} V / 3 A
    </TraceLabel>
    <div className="power-fields">
      <Dial label="Voltage" unit="V" min={0} max={maximum} value={channel.volts} coarse={0.1} fine={0.01}
        disabled={disabled || lockVoltage} onChange={volts => change({ volts })} />
      <Dial label="Current limit" unit="A" min={0} max={3} value={channel.currentLimit} coarse={0.1} fine={0.001}
        disabled={disabled} onChange={currentLimit => change({ currentLimit })} />
    </div>
    <Protection label="OVP" unit="V" value={channel.ovpVolts} min={0.01} max={selected === 2 ? 5.5 : 33}
      disabled={disabled} change={ovpVolts => change({ ovpVolts })} />
    <Protection label="OCP" unit="A" value={channel.ocpAmperes} min={0.001} max={3.3}
      disabled={disabled} change={ocpAmperes => change({ ocpAmperes })} />
  </fieldset>;
}

export function LoadControls({ settings, disabled, change }: {
  settings: LoadSettings; disabled: boolean; change: (patch: Partial<LoadSettings>) => void;
})
{
  const { mode, dynamic } = settings;
  const ratio = { logarithmic: true, coarse: 2, fine: 1.05, disabled };
  return <fieldset disabled={disabled}>
    <div className="power-keys">
      {(["cc", "cv", "cr", "cp"] as const).map(key =>
        <PanelKey key={key} pressed={mode === key}
          onPress={() => change({ mode: key, dynamic: key === "cc" && dynamic })}>{key.toUpperCase()}</PanelKey>)}
      <PanelKey disabled={mode !== "cc"} pressed={dynamic} onPress={() => change({ dynamic: !dynamic })}>Dynamic</PanelKey>
    </div>
    <div className="power-fields">
      {mode === "cc" && <Dial label={dynamic ? "Low current" : "Current"} unit="A" min={0} max={40}
        value={settings.amperes} disabled={disabled} coarse={0.1} fine={0.001} onChange={amperes => change({ amperes })} />}
      {mode === "cv" && <Dial label="Voltage" unit="V" min={0} max={150}
        value={settings.volts} disabled={disabled} coarse={1} fine={0.01} onChange={volts => change({ volts })} />}
      {mode === "cp" && <Dial label="Power" unit="W" min={0} max={200}
        value={settings.watts} disabled={disabled} coarse={1} fine={0.01} onChange={watts => change({ watts })} />}
      {mode === "cr" && <Dial label="Resistance" unit="Ω" min={0.08} max={15000} value={settings.ohms} {...ratio}
        onChange={ohms => change({ ohms })} />}
      {dynamic && <>
        <Dial label="High current" unit="A" min={0} max={40} value={settings.highAmperes}
          disabled={disabled} coarse={0.1} fine={0.001} onChange={highAmperes => change({ highAmperes })} />
        <Dial label="Low time" unit="s" min={1e-6} max={500} value={settings.lowSeconds} {...ratio}
          onChange={lowSeconds => change({ lowSeconds })} />
        <Dial label="High time" unit="s" min={1e-6} max={500} value={settings.highSeconds} {...ratio}
          onChange={highSeconds => change({ highSeconds })} />
        <Dial label="Slew rate" unit="A/s" min={1000} max={2500000} value={settings.slewAmperesPerSecond} {...ratio}
          onChange={slewAmperesPerSecond => change({ slewAmperesPerSecond })} />
      </>}
    </div>
    <Protection label="OVP" unit="V" value={settings.ovpVolts} min={1e-6} max={150}
      disabled={disabled} change={ovpVolts => change({ ovpVolts })} />
    <Protection label="OCP" unit="A" value={settings.ocpAmperes} min={1e-6} max={40}
      disabled={disabled} change={ocpAmperes => change({ ocpAmperes })} />
    <Protection label="OPP" unit="W" value={settings.oppWatts} min={1e-6} max={200}
      disabled={disabled} change={oppWatts => change({ oppWatts })} />
  </fieldset>;
}
