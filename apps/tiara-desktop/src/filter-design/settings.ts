import { parseQuantity } from "../instruments/controls/units";

export const bands = {
  lowpass: { title: "Low-pass", labels: ["Pass", "Stop"], edges: ["10k", "100k"] },
  highpass: { title: "High-pass", labels: ["Stop", "Pass"], edges: ["10k", "100k"] },
  bandpass: { title: "Band-pass", labels: ["Stop 1", "Pass 1", "Pass 2", "Stop 2"], edges: ["5k", "20k", "40k", "100k"] },
  bandstop: { title: "Band-stop", labels: ["Pass 1", "Stop 1", "Stop 2", "Pass 2"], edges: ["5k", "20k", "40k", "100k"] },
};

interface Settings<T>
{
  selectivity: keyof typeof bands;
  approximation: "butterworth" | "chebyshev" | "elliptic" | "inversechebyshev";
  realisation: "passive" | "active";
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
  parts: { name: string; value: string }[];
  netlist: string;
}

export function newFilter(): FilterDraft
{
  return {
    selectivity: "lowpass", approximation: "butterworth", realisation: "passive", seriesFirst: true,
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

export function specification(draft: FilterDraft): FilterSpec
{
  const { selectivity, approximation, realisation, seriesFirst } = draft;
  if (approximation === "inversechebyshev" && realisation !== "active")
  {
    throw Error("Inverse Chebyshev requires Active Gm-C.");
  }
  return {
    selectivity, approximation, realisation, seriesFirst,
    passDb: value("Passband loss", draft.passDb, "dB"), stopDb: value("Stopband loss", draft.stopDb, "dB"),
    edges: draft.edges.map((edge, i) => value(bands[selectivity].labels[i] + " edge", edge, "Hz")),
    resistance: value("Source resistance", draft.resistance, "Ω"),
    capacitance: value("Gyrator capacitance", realisation === "active" ? draft.capacitance : newFilter().capacitance, "F"),
    startHz: value("Sweep start", draft.startHz, "Hz"), stopHz: value("Sweep stop", draft.stopHz, "Hz"),
  };
}

// Files contain editable inputs only. Never accept a cached preview or a netlist.
export async function readFilter(file: File): Promise<FilterDraft>
{
  if (file.size > 16384) { throw Error("The filter settings file exceeds 16 KiB."); }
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
  return draft;
}

export function download(name: string, text: string, type: string)
{
  const link = document.createElement("a");
  link.download = name;
  link.href = URL.createObjectURL(new Blob([text], { type }));
  link.click();
  window.setTimeout(() => URL.revokeObjectURL(link.href), 30000);
}
