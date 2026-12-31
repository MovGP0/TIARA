import { parseQuantity } from "../instruments/controls/units";

export const bands = {
  lowpass: { title: "Low-pass", labels: ["Pass", "Stop"], edges: ["10k", "100k"] },
  highpass: { title: "High-pass", labels: ["Stop", "Pass"], edges: ["10k", "100k"] },
  bandpass: { title: "Band-pass", labels: ["Stop 1", "Pass 1", "Pass 2", "Stop 2"], edges: ["5k", "20k", "40k", "100k"] },
  bandstop: { title: "Band-stop", labels: ["Pass 1", "Stop 1", "Stop 2", "Pass 2"], edges: ["5k", "20k", "40k", "100k"] },
};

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
const maxSource = 64 * 1024;
// JSON can escape any ASCII control character as six bytes.
const maxSettings = 6 * maxSource + 16384;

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

export function fromDtb(filter: DtbFilter, original: number[]): FilterDraft
{
  const { selectivity, approximation, realisation, passDb, stopDb, passDb2, stopDb2, edges, startHz, stopHz } = filter;
  return {
    ...newFilter(), selectivity, approximation, realisation, passDb: String(passDb), stopDb: String(stopDb),
    passDb2: passDb2?.toString(), stopDb2: stopDb2?.toString(), edges: edges.map(String),
    startHz: String(startHz), stopHz: String(stopHz), dtb: { original, filter },
  };
}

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

export function newFilter(): FilterDraft
{
  return {
    selectivity: "lowpass", approximation: "butterworth", realisation: "passive", amplifier: undefined, seriesFirst: true,
    passDb: "3", stopDb: "50", passDb2: undefined, stopDb2: undefined, resistance: "1k", capacitance: "1n",
    edges: bands.lowpass.edges, startHz: "1k", stopHz: "1M",
  };
}

function value(label: string, text: string, unit: string)
{
  const result = parseQuantity(text, unit);
  if (result === undefined || result <= 0) { throw Error(`${label} must be a positive value in ${unit}.`); }
  // Keep the full precision of unscaled DTB numbers. The SI prefix parser
  // rounds scaled quantities to fifteen significant digits.
  return Number.isFinite(Number(text)) ? Number(text) : result;
}

export function newSpice(source = ""): SpiceAmplifier<string>
{
  return { type: "spice", model: "", source, positive: "", negative: "", output: "" };
}

export function checkSourceSize(source: string | File)
{
  const size = typeof source === "string" ? new TextEncoder().encode(source).length : source.size;
  if (size > maxSource) { throw Error("SPICE source exceeds 64 KiB."); }
}

function validateSource(source: string)
{
  if (!source.trim() || source.includes("\0")) { throw Error("Provide a SPICE model as plain text."); }
  checkSourceSize(source);
}

export async function readSpice(file: File)
{
  checkSourceSize(file);
  const source = new TextDecoder("utf-8", { fatal: true }).decode(await file.arrayBuffer());
  validateSource(source);
  return newSpice(source);
}

function amplifierSpec(amp: Amplifier<string>): Amplifier<number>
{
  if (amp?.type === "ideal" || amp?.type === "standard")
  {
    if (Object.keys(amp).length !== 1) { throw Error("Unexpected op-amp settings."); }
    return { type: amp.type };
  }
  const keys = ["type", "model", "source", "positive", "negative", "output", "positiveRail", "negativeRail", "supply"];
  if (amp?.type !== "spice" || Object.keys(amp).some(k => !keys.includes(k)) || typeof amp.source !== "string")
  {
    throw Error("Invalid op-amp settings.");
  }
  validateSource(amp.source);
  const { model, positive, negative, output, positiveRail, negativeRail, supply } = amp;
  const rails = positiveRail !== undefined || negativeRail !== undefined || supply !== undefined;
  const pins = rails ? [positive, negative, output, positiveRail, negativeRail] : [positive, negative, output];
  if ([model, ...pins].some(name => typeof name !== "string" || !/^\S+$/.test(name)))
  {
    throw Error("Enter the .SUBCKT name and assign every terminal.");
  }
  if (new Set(pins.map(name => name?.toUpperCase())).size !== pins.length)
  {
    throw Error("Assign a different .SUBCKT terminal to each pin.");
  }
  if (!rails) { return { type: "spice", model, source: amp.source, positive, negative, output }; }
  if (typeof supply !== "string") { throw Error("Enter the supply voltage for both rails."); }
  return { ...amp, supply: value("Supply", supply, "V") };
}

export function specification(draft: FilterDraft): FilterSpec
{
  const { selectivity, approximation, realisation, seriesFirst } = draft;
  if (approximation === "inversechebyshev" && realisation !== "active")
  {
    throw Error("Inverse Chebyshev requires an active filter.");
  }
  if (draft.amplifier !== undefined && realisation !== "active") { throw Error("A passive filter cannot use an op-amp."); }
  if ((draft.passDb2 !== undefined && selectivity !== "bandstop")
    || (draft.stopDb2 !== undefined && selectivity !== "bandstop" && selectivity !== "bandpass"))
  {
    throw Error("The extra attenuation limits do not apply to this filter.");
  }
  return {
    selectivity, approximation, realisation, seriesFirst,
    ...(draft.amplifier !== undefined && { amplifier: amplifierSpec(draft.amplifier) }),
    passDb: value("Passband loss", draft.passDb, "dB"), stopDb: value("Stopband loss", draft.stopDb, "dB"),
    ...(draft.passDb2?.trim() && { passDb2: value("Passband 2 loss", draft.passDb2, "dB") }),
    ...(draft.stopDb2?.trim() && { stopDb2: value("Stopband 2 loss", draft.stopDb2, "dB") }),
    edges: draft.edges.map((edge, i) => value(bands[selectivity].labels[i] + " edge", edge, "Hz")),
    resistance: value("Source resistance", draft.resistance, "Ω"),
    capacitance: value(draft.amplifier ? "Integrator capacitance" : "Gyrator capacitance",
      realisation === "active" ? draft.capacitance : newFilter().capacitance, "F"),
    startHz: value("Sweep start", draft.startHz, "Hz"), stopHz: value("Sweep stop", draft.stopHz, "Hz"),
  };
}

// Files contain editable inputs only. Never accept a cached preview or a netlist.
export function settingsText(draft: FilterDraft)
{
  specification(draft);
  const { dtb: _dtb, ...settings } = draft;
  const text = JSON.stringify({ format: "tiara-filter-1", settings }, null, 2);
  if (new TextEncoder().encode(text).length > maxSettings) { throw Error("Filter settings exceed the file size limit."); }
  return text;
}

export async function readFilter(file: File): Promise<FilterDraft>
{
  if (file.size > maxSettings) { throw Error("Filter settings exceed the file size limit."); }
  const data = JSON.parse(await file.text());
  const draft = data?.settings;
  const keys = newFilter();
  if (data?.format !== "tiara-filter-1" || !draft || Object.keys(draft).some(key => !Object.hasOwn(keys, key))
    || typeof draft.selectivity !== "string" || !Object.hasOwn(bands, draft.selectivity)
    || !["butterworth", "chebyshev", "elliptic", "inversechebyshev"].includes(draft.approximation)
    || !["passive", "active"].includes(draft.realisation) || typeof draft.seriesFirst !== "boolean"
    || [draft.passDb2, draft.stopDb2].some(text => text !== undefined && typeof text !== "string")
    || !Array.isArray(draft.edges) || draft.edges.length !== bands[draft.selectivity as keyof typeof bands].labels.length
    || [...draft.edges, draft.resistance, draft.capacitance, draft.passDb, draft.stopDb, draft.startHz, draft.stopHz]
      .some(text => typeof text !== "string"))
  {
    throw Error("Choose a TIARA filter settings file.");
  }
  specification(draft);
  return { ...keys, ...draft };
}

export function download(name: string, content: BlobPart, type: string)
{
  const link = document.createElement("a");
  link.download = name;
  link.href = URL.createObjectURL(new Blob([content], { type }));
  link.click();
  window.setTimeout(() => URL.revokeObjectURL(link.href), 30000);
}
