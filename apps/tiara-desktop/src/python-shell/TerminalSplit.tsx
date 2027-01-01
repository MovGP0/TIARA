import { Rsx } from "../instruments/Rsx";
import { type ReactNode } from "react";

export function TerminalSplit({ children, expanded, height, onResize }: {
  children: ReactNode; expanded: boolean; height: number; onResize: (value: number) => void;
})
{
  return <Rsx<number> view="TerminalSplit" snapshot={{ expanded, height }} send={onResize} slots={{ terminal: children }} />;
}
