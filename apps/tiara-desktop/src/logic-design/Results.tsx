import { Rsx } from "../instruments/Rsx";
import type { LogicAnalysis } from "./types";

export const views = ["Truth table", "Minterm / Maxterm", "Karnaugh map", "Quine–McCluskey", "Schematic"] as const;
export type View = typeof views[number];

interface Props
{
  result: LogicAnalysis;
  view: View;
  selected?: string;
  onSelect: (cube?: string) => void;
}

export function Results({ result, view, selected, onSelect }: Props)
{
  return <Rsx<{ cube: string | null }> view="LogicResults" snapshot={{ result, view, selected }}
    send={({ cube }) => onSelect(cube ?? undefined)} />;
}
