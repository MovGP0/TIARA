import { useId, type InputHTMLAttributes } from "react";
import { railSuggestions, type Rail } from "../draftSymbols";
import { Rsx } from "../instruments/Rsx";

type Props = InputHTMLAttributes<HTMLInputElement> & { rail: Rail; dialog?: boolean };

export function RailValueField({ rail, dialog = false, ...input }: Props) {
  const list = useId();
  return <Rsx view="RailValueField" snapshot={{ list, label: rail.label, group: rail.group, suggestions: railSuggestions, dialog }}
    slots={{ input: <input {...input} list={list} maxLength={256} placeholder={rail.label} spellCheck={false}
      aria-describedby={list + "-hint"} /> }} />;
}
