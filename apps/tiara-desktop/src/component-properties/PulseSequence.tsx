import { useLayoutEffect, useRef } from "react";
import { logicDisplay, pulseLevels } from "../pulseLevels";
import { Rsx } from "../instruments/Rsx";
import type { PulseRow } from "../types";

interface Props
{
  rows: PulseRow[];
  fileName: string;
  repeat: boolean;
  rowText: string;
  onRepeat: (enabled: boolean) => void;
  onRowText: (text: string) => void;
  onFile: (action: "load" | "save") => void;
  onChange: (rows: PulseRow[]) => void;
}

const levels = pulseLevels.map(level => [level, logicDisplay[level].option]);
type PulseCommand = "Load" | "Save" | { Repeat: boolean } | { RowText: string }
  | { Change: { rows: PulseRow[]; focus: number | null } };

export function PulseSequence({ rows, fileName, repeat, rowText, onRepeat, onRowText, onChange, onFile }: Props) {
  const host = useRef<HTMLDivElement>(null);
  const focus = useRef<number | null>(null);
  useLayoutEffect(() => {
    const index = focus.current;
    if (index === null) { return; }
    const frame = requestAnimationFrame(() => {
      host.current?.querySelector("tbody")?.rows[index]?.querySelector<HTMLElement>("input:not([readonly]), select")?.focus();
      focus.current = null;
    });
    return () => cancelAnimationFrame(frame);
  }, [rows]);

  function send(command: PulseCommand) {
    if (command === "Load" || command === "Save") { onFile(command === "Load" ? "load" : "save"); }
    else if ("Repeat" in command) { onRepeat(command.Repeat); }
    else if ("RowText" in command) { onRowText(command.RowText); }
    else { focus.current = command.Change.focus; onChange(command.Change.rows); }
  }

  return <div ref={host} style={{ display: "contents" }}>
    <Rsx view="PulseSequence" snapshot={{ rows, levels, fileName, repeat, rowText }} send={send} />
  </div>;
}
