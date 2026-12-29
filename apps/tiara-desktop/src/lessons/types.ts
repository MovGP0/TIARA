import type { Point, Snapshot } from "../types";

export type Mode = "training" | "exam";
export type Kind = { type: "choice" }
  | { type: "troubleshooting"; random?: boolean; faultsEnabled?: boolean; locked?: boolean; editing?: boolean }
  | { type: "dc"; value: number; unit: string; tolerance: number }
  | { type: "ac"; value: number; phase: number; unit: string; tolerance: number };
export interface Task { name: string; prompt: string; file: string; version: number; points: number; advisor: boolean; kind: Kind }
export interface TaskSet { title: string; tasks: Task[] }
export type Answer = { type: "choice"; index: number } | { type: "troubleshooting"; ids: number[] }
  | { type: "dc"; value: number; unit: string } | { type: "ac"; value: number; unit: string; phase: number };
export interface Progress { name: string; points: number; visited: boolean; submitted: boolean }
export interface StudentView
{
  title: string; student: string; mode: Mode; current: number; tasks: Progress[]; prompt: string;
  kind: Kind["type"]; choices: string[]; candidates: number[]; answer: Answer | null; feedback: boolean | null;
  hints: string[]; nextPenalty: number | null; penalty: number;
  troubleshooting?: { enabled: boolean; locked: boolean; editing: boolean; replacements: number[] };
}
export interface Grade
{
  name: string; points: number; earned: number; penalty: number; hints: number; attempts: number;
  correct: boolean; answer: Answer | null; expected: Answer; choices: string[]; labels: Record<string, string>;
  version?: number; replacements?: number[];
}
export interface Report { title: string; student: string; mode: Mode; earned: number; possible: number; tasks: Grade[] }
export interface StudentProgress
{
  status: "ready" | "paused" | "finished"; elapsed: number; current: number; visited: boolean[]; report: Report;
}
export interface Roster { title: string; mode: Mode; students: StudentProgress[]; active: number; exported: boolean }
export type LessonAction =
  | { type: "open" | "close" | "load" | "browse" | "reset" | "finish" | "back" }
  | { type: "save"; set: TaskSet }
  | { type: "start"; set: TaskSet; student: string; mode: Mode; code: string }
  | { type: "select"; index: number }
  | { type: "faults"; enabled: boolean }
  | { type: "replace"; id: number }
  | { type: "addMeter"; kind: "Voltmeter" | "Ammeter"; at: Point }
  | { type: "addWire"; from: Point; to: Point }
  | { type: "remove"; id: number }
  | { type: "restoreWiring" }
  | { type: "reveal"; index: number; confirm: boolean }
  | { type: "submit"; answer: Answer }
  | { type: "interpret"; source: string }
  | { type: "supervise"; code: string }
  | { type: "roster" }
  | { type: "enroll"; student: string }
  | { type: "resume" | "finalize"; index: number }
  | { type: "export"; format: "csv" | "json" }
  | { type: "review"; code: string };

export interface LessonState
{
  token: string;
  stage: "author" | "student" | "finished" | "report" | "supervisor";
  roster?: Roster;
  interpreted?: { answer: Answer; submit: boolean };
  classSize?: number;
  folder?: string;
  set?: TaskSet;
  picked?: { file: string; versions: number[] };
  view?: StudentView;
  sheet?: Snapshot;
  measurements?: string;
  elapsed?: number;
  report?: Report;
}
