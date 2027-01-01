import { useId, useRef } from "react";
import { Rsx } from "../instruments/Rsx";
import { SourceEditor } from "../shared/SourceCode";
import type { SpiceAmplifier } from "./settings";

type Model = SpiceAmplifier<string>;
type ModelCommand =
  | { type: "import" }
  | { type: "change"; field: Exclude<keyof Model, "type" | "source">; value: string }
  | { type: "terminals"; supply: string | null };

interface Props
{
  model: Model;
  onChange: (model: Model) => void;
  onImport: (file: File) => void;
}

export function SpiceModel({ model, onChange, onImport }: Props)
{
  const input = useRef<HTMLInputElement>(null);
  const id = useId();
  function send(command: ModelCommand)
  {
    switch (command.type)
    {
      case "import": input.current?.click(); break;
      case "change": onChange({ ...model, [command.field]: command.value }); break;
      case "terminals": {
        const rail = command.supply === null ? undefined : "";
        onChange({ ...model, positiveRail: rail, negativeRail: rail, supply: command.supply ?? undefined });
        break;
      }
    }
  }
  return <Rsx view="FilterSpiceModel" snapshot={{ id, model }} send={send} slots={{
    file: <input hidden ref={input} type="file" accept=".lib,.cir,.sp,.spi,.spice,.sub,.txt" aria-label="SPICE model file"
      onChange={event => {
        const file = event.target.files?.[0];
        event.target.value = "";
        if (file) { onImport(file); }
      }} />,
    source: <SourceEditor aria-label="SPICE source" language="spice" value={model.source}
      placeholder=".SUBCKT AMP IN+ IN- OUT" onChange={event => onChange({ ...model, source: event.target.value })} />,
  }} />;
}
