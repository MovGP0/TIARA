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
  edges: T[];
  resistance: T;
  capacitance: T;
  startHz: T;
  stopHz: T;
}

export type FilterDraft = Settings<string>;
export type FilterSpec = Settings<number>;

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
    passDb: "3", stopDb: "50", resistance: "1k", capacitance: "1n",
    edges: bands.lowpass.edges, startHz: "1k", stopHz: "1M",
  };
}

function value(label: string, text: string, unit: string)
{
  const result = parseQuantity(text, unit);
  if (result === undefined || result <= 0) { throw Error(`${label} must be a positive value in ${unit}.`); }
  return result;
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
  return {
    selectivity, approximation, realisation, seriesFirst,
    ...(draft.amplifier !== undefined && { amplifier: amplifierSpec(draft.amplifier) }),
    passDb: value("Passband loss", draft.passDb, "dB"), stopDb: value("Stopband loss", draft.stopDb, "dB"),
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
  const text = JSON.stringify({ format: "tiara-filter-1", settings: draft }, null, 2);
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
    || !Array.isArray(draft.edges) || draft.edges.length !== bands[draft.selectivity as keyof typeof bands].labels.length
    || [...draft.edges, draft.resistance, draft.capacitance, draft.passDb, draft.stopDb, draft.startHz, draft.stopHz]
      .some(text => typeof text !== "string"))
  {
    throw Error("Choose a TIARA filter settings file.");
  }
  specification(draft);
  return { ...keys, ...draft };
}

export function download(name: string, text: string, type: string)
{
  const link = document.createElement("a");
  link.download = name;
  link.href = URL.createObjectURL(new Blob([text], { type }));
  link.click();
  window.setTimeout(() => URL.revokeObjectURL(link.href), 30000);
}
