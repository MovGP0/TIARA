import { Rsx } from "../instruments/Rsx";
import { useState } from "react";
import { editorFont } from "../python-shell/EditorSettings";
import type { FlowView } from "./bridge";
import "../shared/source-code.css";

type Format = "asm" | "lst" | "hex";

interface Props {
  view: FlowView;
  block?: number;
  disabled: boolean;
  onExport: (format: Format) => void;
}

export function GeneratedCode({ view, block, disabled, onExport }: Props) {
  const [font] = useState(editorFont);
  return <Rsx<Format> view="FlowGeneratedCode" send={onExport}
    snapshot={{ font, block, disabled, generated: view.generated, problem: view.problem }} />;
}
