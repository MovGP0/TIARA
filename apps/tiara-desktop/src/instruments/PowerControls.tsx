import { Dial } from "./controls/Dial";
import { Rsx } from "./Rsx";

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
  return <Rsx view="PowerProtection" snapshot={{ label, enabled: value !== null }}
    send={() => change(value === null ? max : null)} slots={{
      dial: value !== null && <Dial label={label + " limit"} unit={unit} min={min} max={max} value={value}
        disabled={disabled} coarse={max >= 10 ? 1 : 0.1} fine={0.001} onChange={change} />,
    }} />;
}
