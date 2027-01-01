import { useId, useState } from "react";
import { Rsx } from "../instruments/Rsx";
import { trapFocus, useModal } from "../shared/modal";
import "./netlist-symbolic.css";

export interface SymbolicSettings
{
  kind: "dcSymbolicResult" | "dcSemiSymbolicResult" | "acSymbolicResult" | "acSemiSymbolicResult"
    | "acTransfer" | "acSemiSymbolicTransfer" | "polesAndZeros" | "semiSymbolicTransient";
  node?: string;
  source?: string;
}

type Root = [number, number];

export interface SymbolicReport extends SymbolicSettings
{
  node: string;
  nodes: string[];
  sources: string[];
  expression: string;
  text: string;
  drives: { name: string; magnitude: number; degrees: number }[];
  roots?: { poles: Root[]; zeros: Root[] };
}

interface Props
{
  data: SymbolicReport;
  busy: boolean;
  run: (settings: SymbolicSettings) => Promise<string>;
  close: () => void;
}

type SymbolicCommand =
  | { type: "CalculateCommand" } & SymbolicSettings
  | { type: "FocusCommand" | "CloseCommand" };

export function SymbolicAnalysis({ data, busy, run, close }: Props)
{
  const ref = useModal();
  const id = useId();
  const [error, setError] = useState("");

  function send(command: SymbolicCommand) {
    switch (command.type) {
      case "FocusCommand": return ref.current?.querySelector("select")?.focus();
      case "CloseCommand": if (!busy) close(); return;
      case "CalculateCommand": {
        const { kind, node, source } = command;
        if (!busy) void run({ kind, node, source }).then(setError);
      }
    }
  }

  return <dialog ref={ref} className="workbench-dialog netlist-symbolic" aria-labelledby={id} aria-busy={busy}
    onCancel={event => { event.preventDefault(); if (!busy) close(); }}
    onFocusCapture={event => { if (event.target instanceof HTMLTextAreaElement) event.target.select(); }}
    onKeyDown={event => { event.stopPropagation(); trapFocus(event, ref.current!); }}>
    <Rsx key={JSON.stringify([data.kind, data.node, data.source])}
      view="SymbolicAnalysis"
      snapshot={{ data, busy, id, error }}
      send={send} />
  </dialog>;
}
