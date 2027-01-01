export type Row = { id: number; record?: number | null; unavailable?: boolean; kind: "symbol" | "footprint" | "source" | "database" | "http"; library: string; name: string };
export type Page = { rows: Row[]; total: number };
export type Field = { name: string; value: string };
export type LibraryFormat = ConversionFormat | "tld" | "intlib";
export type SavedLibrary = { name: string; count: number; revision: number; edited: boolean; format?: LibraryFormat };
export type LibraryChange = { name: string; id?: number };
export type ConversionFormat = "kicad_sym" | "ddb" | "schlib";
export type ConversionPreview = { count: number; warnings: string[] };
export type SymbolDefinition = { text: string; fields: Field[] };
export type LibraryEdit =
  | { action: "replace"; id: number; text: string; fields?: Field[] }
  | { action: "add"; text: string }
  | { action: "delete"; id: number }
  | { action: "rename"; name: string };
export type Point = [number, number];
export type PinFunction = { name: string; electrical: string; shape: string };
export type Pin = PinFunction & { number: string; functions?: PinFunction[]; function?: number; show_stack_numbers?: boolean; hidden: boolean; position_nm: Point; angle: number; length_nm: number; name_size_nm: number; number_size_nm: number; unit: number; style: number };
export type CopperFace = { layer: string; corner_radius_mm?: number; shape: string; size_mm: Point; offset_mm: Point };
export type Pad = {
  number: string; kind: string; shape: string; position_mm: Point; angle: number; size_mm: Point; drill_mm: Point | null;
  offset_mm?: Point; corner_radius_mm?: number | null; has_shape_overrides?: boolean; layers: string[];
  /** Complete copper stack when the layer contours differ. One pad and bore, regardless of face count. */
  copper_faces?: CopperFace[];
};
type Model = { path: string; offset_mm: number[]; rotation_deg: number[]; scale: number[]; opacity: number; visible: boolean };
export type ModelInspection = { format: string; bytes: number; counts: [string, number][] };
type Source = { nickname: string; uri: string; enabled: boolean; hidden: boolean; plugin: string; description: string; options: string };
export type PowerScope = "global" | "local";
export type PackageBonds = [number, string][][];
export type LocalModel = { name: string; family: string; values: Record<string,number> } | { name: string; definition: string };
export type SymbolPart = { package_bonds?: PackageBonds; power?: PowerScope; bonds?: string[][]; name: string; fields: Field[]; pins: Pin[]; artwork: Artwork; body_styles: string[]; simulation: Record<string, string> | null; include_in_bom: boolean; on_board: boolean; exclude_from_sim: boolean };
export type Footprint = { name: string; description: string; tags: string; layer: string; fields: Field[]; pads: Pad[]; models: Model[] };
type DatabaseProfile = {
  name: string; description: string; global_keys: boolean; timeout_seconds: number;
  tables: {
    prefix: string; table: string; key: string; symbol: string;
    exclude_bom: string; exclude_board: string; exclude_sim: string;
    fields: { field: string; column: string; display: { placed: boolean; chooser: boolean; show_name: boolean; inherit: boolean } }[];
  }[];
};
export type HttpProfile = {
  name: string; description: string; origin: string; categories_seconds: number; parts_seconds: number;
};
export type HttpAction = { kind:"status" | "connect" | "disconnect" }
  | { kind:"category"; category:string } | { kind:"import"; category:string; part:string };
type HttpEntry = { id:string; name:string; description:string; fields:Field[] };
export type HttpView = { categories:HttpEntry[]; category:string | null; parts:HttpEntry[]; imported:number | null };
type Asset =
  | { kind:"http"; data: HttpProfile }
  | { kind: "database"; data: DatabaseProfile }
  | { kind: "unavailableFootprint"; data: { name: string; description: string; tags: string; pad_count: number; reason: string } }
  | { kind: "source"; data: [Source, string] } | { kind: "symbol"; data: SymbolPart } | { kind: "footprint"; data: Footprint };
export type FootprintComparison = {
  record?: number | null;
  library: string; name: string;
  check: {
    pin_numbers: number; copper_numbers: number; unnumbered_pins: number; unnumbered_copper: number;
    external_pins?: string[]; external_pin_error?: string | null;
    missing: string[]; extra: string[]; ambiguous: string[]; non_copper: string[];
    mapping: { number: string; indices: number[]; reserved: boolean }[] | null;
  };
};
export type EmbeddedFile = { name: string; kind: string; checksum: string };
export type FootprintRecord = { index: number; tag: string; text: string };
export type FootprintDefinition = { revision: number; board: boolean; name: string; records: FootprintRecord[] };
export type FootprintChange = { index: number | null; text: string };
export type FplOptions = { footprint: Footprint; warnings: string[]; libraries: { id: number; label: string; groups: string[] }[] };
export type FplRequest = { id: number; revision: number; libraryId: number | null; name: string; group: string; warnings: string[] };
export type FootprintDraft = { footprint: Footprint; geometry: import("./FootprintPreview").Geometry };
export type ResourceVerification = { bytes: number; legacy: boolean };
export type Detail = {
  disjointUnits?: number[];
  iecReference?: string;
  library?: string;
  record?: number | null;
  resources?: EmbeddedFile[];
  editableFootprint?: boolean;
  boardFootprint?: boolean;
  geometry?: import("./FootprintPreview").Geometry | null;
  geometryIssue?: string | null;
  asset: Asset; links: { path: string; status: string }[]; footprint_id: number | null;
  footprint_issue: string | null; footprint_check: FootprintComparison | null;
};

export type Color = [number, number, number, number];
type Label = {
  value: string; at: Point; angle: number; size_nm: Point; thickness_nm?: number; face: string | null;
  bold: boolean; italic: boolean; justify: string[]; color: Color | null;
  box_size: Point | null; margins: [number, number, number, number];
};
type Geometry =
  | { kind: "rectangle"; start: Point; end: Point }
  | { kind: "circle"; center: Point; radius_nm: number }
  | { kind: "arc"; start: Point; mid: Point; end: Point }
  | { kind: "polyline" | "bezier"; points: Point[] }
  | { kind: "text"; label: Label };
export type Graphic = {
  unit: number; style: number; geometry: Geometry;
  stroke: { width_nm: number; pattern: string; color: Color | null };
  fill: { kind: "none" | "outline" | "background" } | { kind: "color"; rgba: Color };
};
export type Drawing = { package?: { instance: number; bonds: PackageBonds }; power?: PowerScope; supplies?: Pin[]; bonds?: string[][]; style: number; style_name: string; grid_nm: number; pins: Pin[]; artwork: Artwork };
export type Artwork = { graphics: Graphic[]; show_names: boolean; show_numbers: boolean; name_offset_nm: number };

export type Mesh = {
  visible: boolean;
  surfaces: {
    positions: number[][];
    normals: number[][];
    colors?: number[][];
    triangles: number[][];
    solid: boolean;
    material: { diffuse: number[]; emissive: number[]; specular: number[]; shininess: number; opacity: number };
  }[];
};
