export type Point = [number, number];
export interface Land
{
  number: string; at: Point; size: Point; angle: number; kind: string; shape: string;
  drill: Point | null; radius: number | null; net: string | null; layers: string[];
  stack?: { back: { shape: string; size: Point; offset: Point } };
}
export interface Package
{
  reference: string; value: string; footprint: string; at: Point | null; rotation: number; pads: Land[];
  graphics?: import("../parts/footprintDrawing").Geometry["graphics"];
  fpl?: { origin: "installation" | "catalog" | "session"; library: string; record: number } | null;
}
export interface Rules
{
  layers: number;
  grid: number;
  clearance: number;
  width: number;
  classes: { name: string; width: number }[];
  nets: { net: string; class: string | null; width: number | null }[];
}
export type Layer = "front" | "back";
export type LegendLayer = "frontSilk" | "backSilk" | "frontAssembly" | "backAssembly";
export interface Legend
{
  text: string;
  at: Point;
  layer: LegendLayer;
  height: number;
  rotation: number;
  mirrored: boolean;
}
export interface Track { net: string; width: number; points: Point[]; layer?: Layer }
export interface Layout { width: number; height: number; parts: Package[]; tracks: Track[]; rules?: Rules; legends?: Legend[] }
export interface Setup
{
  width: number; height: number; unit: "mm" | "inch"; template: boolean; autoPlace: boolean; autoRoute: boolean;
}
export interface FootprintAssignment
{
  name: string; ready: boolean;
  source?: string | null;
  issue?: string | null;
  choices?: { id: number; label: string }[];
}
export interface Proposal
{
  engine: "builtin" | "topola";
  tracks: Track[];
  layer: Layer;
  length: number;
  nets: number;
  issues: string[];
}
export interface DrcIssue
{
  message: string;
  kind: "placement" | "collision" | "clearance" | "edge" | "width" | "unrouted" | "dangling" | "incomplete";
  net?: string; layer?: Layer;
  targets: ({ reference: string; pad?: number } | { track: number; segment?: number; point?: number })[];
}
interface FieldChange { reference: string; before: string; after: string }
export interface ForwardSummary
{
  name: string;
  added: string[];
  removed: string[];
  footprints: FieldChange[];
  values: FieldChange[];
  pads: { reference: string; number: string; before: string | null; after: string | null }[];
  renamedNets: { before: string; after: string }[];
  removedTracks: number[];
  removedRules: string[];
  removedCopper: { net: string; layer: Layer; width: number; start: Point; end: Point }[];
}
export interface PcbView
{
  session: string;
  revision: number;
  name: string;
  projects: { name: string; matching: boolean; format: "tiara" | "tpc" }[];
  footprints: FootprintAssignment[];
  setup: Setup;
  template: { name: string; width: number; height: number; rules?: Rules; autoPlace?: boolean; autoRoute?: boolean } | null;
  layout: Layout | null;
  topolaAvailable?: boolean;
  proposal?: Proposal | null;
  diagnostics?: DrcIssue[];
  forward?: ForwardSummary | null;
  canBackAnnotate?: boolean;
  issues: string[];
  dirty: boolean;
  canUndo: boolean;
  canRedo: boolean;
  message: string | null;
}

export type Edit =
  | { kind: "legend"; index: number | null; legend: Legend }
  | { kind: "removeLegend"; index: number }
  | { kind: "place"; reference: string; at: Point | null; rotation: number }
  | { kind: "autoPlace" | "autoRoute" | "clearTracks" }
  | { kind: "route"; net: string; points: Point[] }
  | { kind: "routeOn"; net: string; points: Point[]; layer: Layer }
  | { kind: "reshape"; index: number; points: Point[] }
  | { kind: "rules"; rules: Rules; resize: boolean }
  | { kind: "removeTrack"; index: number }
  | { kind: "resize"; width: number; height: number };

export type Request =
  | { kind: "previewForward"; project: number }
  | { kind: "applyForward" | "discardForward" }
  | { kind: "backAnnotate"; changes: Record<string, string> }
  | { kind: "openProject" | "browse" | "undo" | "redo" | "save" | "saveAs" | "saveTemplate" | "export" | "close" }
  | { kind: "topola" | "previewRoutes"; layer: Layer; nets: string[] }
  | { kind: "acceptRoutes"; nets: string[] }
  | { kind: "discardRoutes" }
  | { kind: "footprint"; name: string }
  | { kind: "selectFootprint"; name: string; id: number }
  | ({ kind: "start"; project: number | null } & Setup)
  | { kind: "edit"; edit: Edit };

export type Action = { kind: "open"; owner: string } | (Request & Pick<PcbView, "session" | "revision">);
export type Send = (request: Request) => Promise<PcbView | undefined>;
export interface DesignProps
{
  active: boolean;
  view: PcbView;
  send: Send;
  busy: boolean;
  error: string;
  close: () => void;
}
