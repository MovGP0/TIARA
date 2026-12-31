import { benchPalette, type InstrumentKind } from "./instrumentSymbols.ts";
import { railPalette, type RailKind } from "./draftSymbols.ts";

export interface Point { x: number; y: number }
export type Kind = "R" | "C" | "L" | "D" | "V" | "I" | "VG" | "IG" | "Speaker" | RailKind | InstrumentKind;
export type ShapeKind = "Line" | "ArrowLinear" | "ArrowRoundedCorner" | "ArrowCircular" | "Polygon" | "Rectangle" | "Ellipse" | "Arc";
export type AnalysisMarkerKind = "Input" | "Output";
export type NoteKind = "Text" | AnalysisMarkerKind;
export type Tool = "select" | "pan" | "zoomWindow" | "wire" | "netLabel" | "bus" | "hideReconnect" | "voltageProbe" | "optimizationTarget" | "controlObject" | "insertFault" | "revertFault" | "pastePicture" | "pasteSelection" | "placeMacro" | Kind | `shape:${ShapeKind}` | "note:Text" | `marker:${AnalysisMarkerKind}` | `library:${number}:${number}:${number}` | `model:${number}` | `component:${string}`;
export interface SheetShape { id: number; kind: ShapeKind; from: Point; to: Point; points?: Point[] }
export interface TextProperties
{
  fontFamily: string;
  fontSize: number;
  fontColor: number;
  fontStyle: number;
  /** Exponent size and overlap, index size and overlap, fraction gap and special overlap, in percent. */
  ratios: number[];
}
export interface TextAppearance
{
  border: "none" | "solid" | "dotted";
  background: number | null;
  popup: boolean;
  properties?: TextProperties;
}
export interface SheetNote
{
  id: number;
  kind: NoteKind;
  purpose?: "GlobalParameters" | "SpiceCommands" | "PythonScript";
  textFormat?: "Plain" | "Tina";
  at: Point;
  text: string;
  marker?: { reference: Point; subtype: number };
  nativeCaptionAbsent?: boolean;
  appearance?: TextAppearance;
  nativeText?: {
    ratios?: number[];
    borderStyle?: TextAppearance["border"];
    subGrid: [number, number]; fontFamily: string; fontColor: number; fontSize: number; fontStyle: number;
    symbolFont: string; mode: number; background: number | null; border: boolean; lineAttributes: number[];
  };
}
export interface Part
{
  id: number;
  kind: string;
  at: Point;
  rotation: "None" | "Quarter" | "Half" | "ThreeQuarters";
  mirrored: boolean;
  label: string;
  value: string;
  hidden: boolean;
  locked: boolean;
  tolerancePercent?: number;
  catalogue?: CatalogueIdentity;
  registry?: RegistryIdentity;
  pins: { name: string; offset: Point }[];
}
export interface RegistryIdentity { id: string; name: string; code: number; handler: string; library: string; symbol: CatalogueIdentity["symbol"]; designator: string }
export interface CatalogueIdentity
{
  catalogue: string;
  name: string;
  maker: string;
  category: string;
  kind: "Subcircuit" | "Model" | "VhdlMacro" | "NativeMacro";
  symbol: { Stored: { library: string; device: string } } | { Default: string } | { Component: number } | { Drawn: string } | { Macro: string } | { Automatic: string[] }
    | { Library: { unit: number; drawing?: import("./parts/types").Drawing; fields: [string, string][]; numbers: string[]; pin_names: string[];
        exclude_from_sim: boolean; include_in_bom: boolean; on_board: boolean } } | "Unresolved";
  model_pins: string[];
}
export interface ModelPreview { part: Part; symbol: PartSymbol }
export type GeneratorSignalKind = "pulse" | "unitStep" | "trapezoidal" | "sine" | "square" | "triangle" | "cosine" | "program" | "piecewiseLinear" | "wav" | "noise";
export interface GeneratorSignal { kind: GeneratorSignalKind; values: string[] }
export interface PwlSourceFile { name: string; text: string }
export interface WavSourceFile { path: string; absolute: boolean }
export interface GeneratorPreview { unit: "V" | "A"; points: [number, number][]; wav_channels?: number }
export interface StorageStartup { value: string; enabled: boolean }
export type PulseLevel = "low" | "high" | "dontCare" | "highImpedance";
export interface PulseRow { time: string; level: PulseLevel }
export interface PulseDraft { rows: PulseRow[]; repeatFrom: number }
export interface ComponentProperties
{
  session: string;
  part: Part;
  value_editor?: { kind: "plain" | "readOnly" | "numericPassive" | "diodeModel" }
    | { kind: "potentiometer"; resistance: string; wiper: string };
  generator_signal?: GeneratorSignal;
  storage_startup?: StorageStartup;
  storage_startup_can_disable?: boolean;
  fault?: "normal" | "open" | "short";
  bom_parameters?: [string, string, string, string];
  bom_headings?: import("./bill-of-materials/types").BomHeadings;
  module_name?: string;
  module_name_editable?: boolean;
  digital_pulse?: PulseDraft;
  switch_high?: boolean;
  speaker_io?: "none" | "mono" | "left" | "right";
  digital_pulse_error?: string;
  impedance_frequency_editable?: boolean;
  /** Present only for draft voltage/current sources whose value the native side can preview. */
  draft_source_unit?: "V" | "A";
}
export interface Wire { id: number; from: Point; to: Point; kind: string }
/** Pin is the 1-based position in part.pins. A wire is addressed by ID alone. */
export interface ConnectionEnd { id: number; pin?: number }
export interface VirtualLabel { id?: number; at?: Point; offset?: Point; end: ConnectionEnd; label: string; error?: string }
export interface VirtualLink { from: ConnectionEnd; to: ConnectionEnd }
// Render-only projection. All coordinates and bounds are local grid squares;
// Picture runs keep their source pixel coordinates.
export interface Bounds { left: number; top: number; right: number; bottom: number }
export type NativePrimitive =
  | { type: "library"; drawing: import("./parts/types").Drawing }
  | { type: "line"; from: Point; to: Point }
  | { type: "shape"; mode: "rectangle" | "ellipse" | "quarterArc"; from: Point; to: Point;
      stroke: [number, number, number]; fill: [number, number, number] | null; width: number }
  | { type: "text"; at: Point; text: string; font: string; emSize: number; metricUnit: number; bold: boolean; italic: boolean;
      color: [number, number, number]; overbars: { start: number; end: number }[]; rightCenter?: boolean }
  | { type: "polyline"; points: Point[] }
  | { type: "polygon"; points: Point[]; stroke: [number, number, number]; fill: [number, number, number] | null; width: number }
  | { type: "picture"; at: Point; pixelSize: number; width: number; height: number; monochrome: boolean;
      runs: { x: number; y: number; width: number; height: number; rgb: [number, number, number] }[] };
export interface PartSymbol
{
  id: number;
  class: number | null;
  name: string;
  /** Physical pads in electrical pin order. Empty slots are unmapped. */
  packagePads?: string[][];
  symbolEditor?: "block" | "macro" | null;
  hdlSource?: "vhdl" | "verilog";
  available: boolean;
  automatic?: boolean;
  bounds: Bounds;
  primitives: NativePrimitive[];
  notices: string[];
}
export interface FootprintRow
{
  id: number;
  class: number;
  component: string;
  label: string;
  unit: number;
  footprint: string;
  swapped?: boolean;
  restriction: string | null;
}
export interface FootprintChange { id: number; previous: string; footprint: string }
export interface ExamManagerState
{
  token: string;
  version: number;
  versions: number[];
  eligible: number[];
  faults: { id: number; value: string }[];
  answers: { text: string; correct: boolean }[];
  hints: { text: string; penalty: number }[];
}

export type ExamAction =
  | { type: "toggle" }
  | { type: "selectVersion"; version: number }
  | { type: "mapHardware"; mask: number; reservation: string | null }
  | { type: "newVersion" | "deleteVersion" | "revertAll" | "testVersion" }
  | { type: "setFault"; id: number; value: string }
  | { type: "revert"; id: number }
  | { type: "saveAnswer"; index: number | null; text: string; correct: boolean }
  | { type: "deleteAnswer" | "deleteHint"; index: number }
  | { type: "saveHint"; index: number | null; insert: boolean; text: string; penalty: number };

export interface SchematicGroup
{
  id: number;
  name: string;
  parent?: number | null;
  members: number[];
  ports: { key: string; at: Point; bus: boolean }[];
}

export interface Snapshot
{
  groups?: SchematicGroup[];
  activeGroup?: number | null;
  examManager?: ExamManagerState;
  canSolveDraftNodal?: boolean;
  interactiveOwner?: string;
  mcuFlowchart?: number | null;
  footprints?: FootprintRow[];
  impedanceMeters?: import("./instruments/types").SchematicMeter[];
  quickMeters?: import("./instruments/types").QuickMeter[];
  instrumentTerminals?: Record<number, boolean[]>;
  virtualLabels?: VirtualLabel[];
  virtualLinks?: VirtualLink[];
  clipboardSource?: string;
  pictureSource?: string;
  nodalProbePage?: string;
  documentId?: string;
  documents?: { id: string; name: string; modified: boolean }[];
  macroDepth?: number;
  spiceLink?: { id: number; model: string; file: string; resolved: boolean; legacy: boolean };
  optimizationTarget?: { id: number; label: string; node: string | null };
  controlObject?: { id: number; label: string; node: string | null };
  rules?: import("./electrical-rules-check/types").RulesReport;
  name: string;
  parts: Part[];
  wires: Wire[];
  netNames?: { at: Point; name: string; wire?: number; visible?: boolean }[];
  shapes: SheetShape[];
  notes: SheetNote[];
  pictures?: SheetPicture[];
  pendingPicture?: SheetPicture;
  titleBlocks?: import("./title-block/TitleBlock").Block[];
  pendingSelection?: SelectionPlacementPreview;
  formattedNotes?: { id: number; content: import("./formatted-text/types").EquationText }[];
  selected: number[];
  modified: boolean;
  canUndo: boolean;
  canRedo: boolean;
  canPaste: boolean;
  canInsertOutputMarker: boolean;
  notices: string[];
  access: "edit" | "inspect";
  format: "tsm" | "tsc";
  symbols: PartSymbol[];
}
export interface SheetPicture
{
  id: number;
  x: number;
  y: number;
  width: number;
  height: number;
  inset: number;
  borderWidth: number;
  border: string | null;
  background: string | null;
  media: "gif" | "metafile" | null;
  actionLink?: string;
}
export interface SelectionPlacementPreview extends Pick<Snapshot, "parts" | "wires" | "shapes" | "notes" | "pictures" | "titleBlocks" | "symbols" | "formattedNotes" | "virtualLabels">
{
  id: number;
  anchor: Point;
  duplicateWireIds?: string[];
}
export interface PictureProperties
{
  scale: [number, number];
  appearance: { border: number | null; borderWidth: number; background: number | null };
  actionLink: string;
}
export interface PicturePropertyInfo
{
  properties: PictureProperties;
  canScale: boolean;
  helpAvailable: boolean;
  borderColor: string | null;
  backgroundColor: string | null;
}
export type Edit =
  | { type: "place"; kind: Kind; at: Point }
  | { type: "placeMacro"; at: Point }
  | ({ type: "placeLibraryPart"; model?: import("./parts/types").LocalModel; package?: { instance: number; owner: string }; functions?: [string,number][]; at: Point } & import("./parts/symbolSelection").SymbolSelection)
  | { type: "placeModel"; id: number; at: Point }
  | { type: "placeComponent"; id: string; at: Point }
  | { type: "placePicture"; owner: string; id: number; at: Point }
  | { type: "placeSelection"; owner: string; id: number; at: Point; renameDuplicateWireIds?: boolean }
  | { type: "wire"; from: Point; to: Point }
  | { type: "virtualLabel"; owner: string; end: ConnectionEnd; label: string }
  | { type: "netLabel"; owner: string; id?: number; end: ConnectionEnd; label: string; offset: Point }
  | { type: "bus"; from: Point; to: Point }
  | { type: "toggleWireCrossing"; at: Point }
  | { type: "shape"; kind: ShapeKind; from: Point; to: Point }
  | { type: "polygon"; points: Point[] }
  | { type: "note"; kind: "Text"; at: Point }
  | { type: "analysisMarker"; kind: AnalysisMarkerKind; at: Point; reference: Point }
  | { type: "markerLabel"; owner: string; previous: SheetNote; label: string }
  | { type: "select"; id: number | null }
  | { type: "selectNet"; id: number }
  | { type: "optimizationTarget"; id: number | null }
  | { type: "controlObject"; id: number | null }
  | { type: "selectMany"; ids: number[]; add: boolean }
  | { type: "group" }
  | { type: "ungroup" }
  | { type: "focusGroup"; id: number | null }
  | { type: "createGroup"; name: string; parent: number | null }
  | { type: "renameGroup"; id: number; name: string }
  | { type: "deleteGroup"; id: number }
  | { type: "assignGroup"; ids: number[]; target: number | null }
  | { type: "reparentGroup"; id: number; parent: number | null }
  | { type: "value"; id: number; value: string }
  | { type: "componentPlacement"; owner: string; id: number; from: Point; fromRotation: Part["rotation"]; at: Point; rotation: Part["rotation"] }
  | { type: "footprints"; owner: string; changes: FootprintChange[] }
  | { type: "pinFunction"; owner: string; id: number; number: string; previous: number; choice: number }
  | { type: "componentReference"; owner: string; id: number; previous: string; label: string }
  | { type: "move"; dx: number; dy: number }
  | { type: "drag"; id: number; from: Point; to: Point; selected: number[] }
  | { type: "dragPicture"; id: number; from: [number, number]; dx: number; dy: number; selected: number[] }
  | { type: "dragTitleBlock"; id: number; from: [number, number]; dx: number; dy: number; selected: number[] }
  | { type: "undo" | "redo" | "delete" | "rotate" | "rotateLeft" | "mirror" | "selectAll" | "copy" | "cut" | "paste" | "hide" | "clearLocks" | "renumber" }
  | { type: "lock"; locked: boolean }
  | { type: "arrange"; command: "mnBringToFront" | "mnSendToBack" | "mnBringForward" | "mnSendBackward" };
export interface ComponentEntry
{
  /** Unique row ID. Only the opaque key is valid for preview and placement. */
  id: string;
  key?: string;
  semanticId?: string;
  name: string;
  kind: Kind | null;
  nativeKind?: string;
  category: string | null;
  variants?: ComponentEntry[];
}
export interface ComponentGroup
{
  id: string;
  name: string;
  imported?: boolean;
  registration?: string;
  entries: ComponentEntry[];
}
export interface LibrarySnapshot { revision: string; installed: boolean; totalModels: number; categories: string[]; groups: ComponentGroup[] }
export interface CatalogueQuery { text: string; category: string; offset: number }
export interface ModelEntry { id: number; name: string; maker: string; category: string; kind: string; pins: string[]; reason: string }
export interface CataloguePage { total: number; offset: number; limit: number; entries: ModelEntry[] }
export const emptySnapshot: Snapshot = {
  name: "Untitled circuit", parts: [], wires: [], selected: [], modified: false,
  canUndo: false, canRedo: false, notices: [], access: "edit",
  canPaste: false, canInsertOutputMarker: true,
  shapes: [], notes: [],
  format: "tsm", symbols: [],
};
export const palette: { kind: Kind; name: string; value: string; measurement?: string; group?: string }[] = [
  { kind: "R", name: "Resistor", value: "1k" },
  { kind: "C", name: "Capacitor", value: "100n" },
  { kind: "L", name: "Inductor", value: "1m" },
  { kind: "D", name: "Diode", value: "" },
  { kind: "V", name: "Voltage source", value: "10" },
  { kind: "I", name: "Current source", value: "1m" },
  ...railPalette,
  { kind: "Voltmeter", name: "Voltmeter", value: "", measurement: "Voltage · parallel" },
  { kind: "Ammeter", name: "Ammeter", value: "", measurement: "Current · series" },
  { kind: "Ohmmeter", name: "Ohmmeter", value: "", measurement: "DC resistance" },
  { kind: "ImpedanceMeter", name: "Impedance meter", value: "1k", measurement: "Impedance / LCR · 1 kHz" },
  ...benchPalette,
];
