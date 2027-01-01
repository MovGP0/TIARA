import { Dial } from "./controls/Dial";
import { PanelKey } from "./controls/PanelControls";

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
