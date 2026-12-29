import { Schematic } from "../Schematic";
import type { Snapshot } from "../types";

export function LessonCircuit({ sheet }: { sheet: Snapshot })
{
  return <div className="lesson-circuit" style={{ display: "flex", height: "100%", minHeight: 0 }}>
    <Schematic fitOnResize document={sheet} tool="pan" enabled={false}
      onEdit={() => Promise.resolve()} onCursor={() => {}} onEscape={() => {}} />
  </div>;
}
