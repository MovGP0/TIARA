import { useId } from "react";
import { helpPhasorVector } from "../bridge";
import { PresentationEditor } from "./PresentationDialogs";
import type { VectorStyle } from "./phasorGeometry";

export function PhasorPropertiesDialog({ index, presentation, names, helpAvailable, onSubmit, onCancel }: {
  index: number;
  presentation: VectorStyle;
  names: readonly string[];
  helpAvailable: boolean;
  onSubmit: (value: VectorStyle) => void;
  onCancel: () => void;
})
{
  const group = useId();
  return <PresentationEditor key={index} title="Vector properties" initial={presentation}
    options={{ kind: "vector", group, index, names }} colorIndex={index}
    helpAvailable={helpAvailable} onHelp={helpPhasorVector} onCancel={onCancel} onSubmit={onSubmit} />;
}
