import {
  check_filter_size, check_filter_source_size, filter_bands, filter_from_dtb, filter_settings_text,
  filter_specification, new_filter, new_filter_spice, read_filter_settings, validate_filter_source,
} from "../wasm.ts";

type Selectivity = "lowpass" | "highpass" | "bandpass" | "bandstop";
type Band = { title: string; labels: string[]; edges: string[] };
export const bands = Object.fromEntries(JSON.parse(filter_bands())) as Record<Selectivity, Band>;

export interface SpiceAmplifier<T>
{
  type: "spice";
  model: string;
  source: string;
  positive: string;
  negative: string;
  output: string;
  positiveRail?: string;
  negativeRail?: string;
  supply?: T;
}

type Amplifier<T> = { type: "ideal" | "standard" } | SpiceAmplifier<T>;

interface Settings<T>
{
  selectivity: keyof typeof bands;
  approximation: "butterworth" | "chebyshev" | "elliptic" | "inversechebyshev";
  realisation: "passive" | "active";
  amplifier?: Amplifier<T>;
  seriesFirst: boolean;
  passDb: T;
  stopDb: T;
  passDb2?: T;
  stopDb2?: T;
  edges: T[];
  resistance: T;
  capacitance: T;
  startHz: T;
  stopHz: T;
}

export type FilterSpec = Settings<number>;
export interface DtbFilter extends Pick<FilterSpec, "selectivity" | "approximation" | "realisation" | "passDb" | "stopDb"
  | "passDb2" | "stopDb2" | "edges" | "startHz" | "stopHz">
{
  description: string;
  order: number;
  gain: number;
  sections: number[][];
  encoding: string;
  points: Sample[];
}

export type FilterDraft = Settings<string> & { dtb?: { original: number[]; filter: DtbFilter } };

export interface Sample { hz: number; db: number; phase: number }
export interface FilterPreview
{
  order: number;
  drive: number;
  load: number;
  points: Sample[];
  edges: Sample[];
  targetEdges?: Sample[];
  parts: { name: string; value: string }[];
  netlist: string;
}

export function fromDtb(filter: DtbFilter, original: number[]): FilterDraft
{
  // Preserve JS decimal representations across the editable DTB round trip.
  const { points: _points, sections: _sections, ...inputs } = filter;
  const text = JSON.stringify(inputs, (_, value) => typeof value === "number" ? String(value) : value);
  return { ...JSON.parse(filter_from_dtb(text)), dtb: { original, filter } };
}

export function newFilter(): FilterDraft
{
  return JSON.parse(new_filter());
}

export function newSpice(source = ""): SpiceAmplifier<string>
{
  return JSON.parse(new_filter_spice(source));
}

export function checkSourceSize(source: string | File)
{
  check_filter_source_size(typeof source === "string" ? new TextEncoder().encode(source).length : source.size);
}

export async function readSpice(file: File)
{
  checkSourceSize(file);
  const source = new TextDecoder("utf-8", { fatal: true }).decode(await file.arrayBuffer());
  validate_filter_source(source);
  return newSpice(source);
}

export function specification({ dtb: _dtb, ...inputs }: FilterDraft): FilterSpec
{
  return JSON.parse(filter_specification(JSON.stringify(inputs)));
}

export function settingsText({ dtb: _dtb, ...inputs }: FilterDraft)
{
  return filter_settings_text(JSON.stringify(inputs));
}

export async function readFilter(file: File): Promise<FilterDraft>
{
  check_filter_size(file.size);
  return JSON.parse(read_filter_settings(await file.text()));
}

export function download(name: string, content: BlobPart, type: string)
{
  const link = document.createElement("a");
  link.download = name;
  link.href = URL.createObjectURL(new Blob([content], { type }));
  link.click();
  window.setTimeout(() => URL.revokeObjectURL(link.href), 30000);
}
