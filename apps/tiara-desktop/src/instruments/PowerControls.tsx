import { Dial } from "./controls/Dial";
import { PanelKey } from "./controls/PanelControls";
import { TraceLabel } from "./controls/PanelControls";
import type { SupplyChannel } from "./powerTypes";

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

export function Protection({ label, unit, value, min, max, change, disabled }: Threshold)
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
