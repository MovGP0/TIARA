import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Snapshot } from "../types";

export type BlockSpec =
  | { kind: "start" | "stop" }
  | { kind: "delay"; duration: number; micros: boolean }
  | { kind: "code"; lines: string[] }
  | { kind: "copy" | "add"; variable: string; source: string }
  | { kind: "writeVariable"; port: string; variable: string; mask: number }
  | { kind: "assign"; variable: string; value: number }
  | { kind: "testBit"; variable: string; bit: number }
  | { kind: "read"; variable: string; port: string; mask: number }
  | { kind: "write"; port: string; value: number; mask: number };

export interface FlowBlock {
  id: number;
  kind: BlockSpec["kind"] | "interrupt" | "compare" | "arithmetic";
  label: string;
  userLabel: string;
  paths: number[][][];
  captions: string[];
  delay: number | null;
  unit: string;
  lines: string[];
  x: number;
  y: number;
  spec: BlockSpec | null;
}

export interface FlowConnection {
  source: number;
  destination: number;
  branch: number;
  input: number;
  paths: number[][][];
}

export type FlowTarget = "PIC16F84A" | "PIC16F73";

export interface FlowView {
  version?: number;
  link?: { owner: string; id: number; component: string; frequencyHz: number } | null;
  updatedCircuit?: Snapshot | null;
  target: FlowTarget;
  session: string;
  revision: number;
  name: string;
  dirty: boolean;
  canUndo: boolean;
  canRedo: boolean;
  blocks: FlowBlock[];
  connections: FlowConnection[];
  generated: { asm: string; lst: string; hex: string } | null;
  problem: string;
  notice: string;
}

export type Leave = { type: "new" | "open" | "close"; discard: boolean }
  | { type: "openMcu"; owner: string; id: number; discard: boolean };

export type FlowAction =
  | { type: "target"; target: FlowTarget }
  | Leave
  | { type: "save" | "saveAs" | "undo" | "redo" }
  | { type: "export"; format: "asm" | "lst" | "hex" }
  | { type: "add"; x: number; y: number; block: BlockSpec }
  | { type: "update"; id: number; block: BlockSpec }
  | { type: "label"; id: number; text: string }
  | { type: "move"; id: number; x: number; y: number }
  | { type: "delete"; id: number }
  | { type: "connect"; source: number; branch: number; destination: number }
  | { type: "disconnect"; source: number; branch: number };

export function flowchart(view: FlowView | null, action: FlowAction) {
  return invoke<FlowView | null>("flowchart", {
    request: { session: view?.session ?? null, revision: view?.revision ?? 0, action },
  });
}

export function setFlowchartDraft(session: string, dirty: boolean) {
  return invoke<void>("set_flowchart_draft", { session, dirty });
}

export function onFlowchartExit(close: () => void) {
  return listen("tiara:flowchart-close-before-exit", close);
}
