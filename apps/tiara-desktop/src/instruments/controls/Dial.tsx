import { useId } from "react";
import { Rsx } from "../Rsx";
import "./controls.css";

interface DialProps
{
  label: string;
  unit: string;
  value: number;
  min: number;
  max: number;
  coarse: number;
  fine: number;
  /** Positive scales can span many decades. Use a ratio per detent. */
  logarithmic?: boolean;
  disabled?: boolean;
  linked?: boolean;
  hasPendingEdit?: () => boolean;
  onChange: (value: number) => void;
}

type DialCommand = { value: number };

export function Dial({ label, unit, value, min, max, coarse, fine, logarithmic = false, disabled = false, linked = false,
  hasPendingEdit, onChange }: DialProps)
{
  const id = useId();
  return <Rsx view="InstrumentDial" snapshot={{
    id, label, unit, value, min, max, coarse, fine, logarithmic, disabled, linked,
  }} send={(command: DialCommand) => {
    if (command.value !== value || hasPendingEdit?.()) { onChange(command.value); }
  }} />;
}
