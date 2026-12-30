import { useId, type InputHTMLAttributes } from "react";
import { railSuggestions, type Rail } from "../draftSymbols";

type Props = InputHTMLAttributes<HTMLInputElement> & { rail: Rail; dialog?: boolean };

export function RailValueField({ rail, dialog, ...input }: Props)
{
  const list = useId();
  const Hint = dialog ? "small" : "p";
  const suggestions = rail.group === "Power" ? railSuggestions.Power : railSuggestions.Ground;
  return <>
    <label className={dialog ? "dialog-field" : "value-field"}>Value (net label)
      <input {...input} list={list} maxLength={256} placeholder={rail.label} spellCheck={false} aria-describedby={list + "-hint"} />
    </label>
    <datalist id={list}>
      {[...new Set([rail.label, ...suggestions])].map(name => <option key={name} value={name} />)}
    </datalist>
    <Hint id={list + "-hint"} className={dialog ? undefined : "value-field"}>Matching net labels connect without a wire.</Hint>
  </>;
}
