export interface Scheme {
  id: string;
  name: string;
  mode: "light" | "dark";
  colors: string[];
  mappings: string[];
}

export interface ColorSchemes {
  definitions: Scheme[];
  active: string | null;
  autoShape: number;
}

// The native settings file stores these roles and mapping sources by index.
// Keep the order stable when changing labels or defaults.
export const roles = [
  ["Paper", "sheet", "#ffffff", "#000000"],
  ["Grid", "grid", "#b4c3d6", "#414a58"],
  ["Symbol outlines", "symbol", "#192f51", "#edf3ff"],
  ["Symbol paper", "body-paper", "#ffffff", "#101827"],
  ["Wires", "wire", "#007562", "#49e7ba"],
  ["Buses", "bus", "#006494", "#68bbff"],
  ["Junctions", "junction", "#005c4d", "#73ffdc"],
  ["Pin outlines", "pin", "#007562", "#49e7ba"],
  ["Pin centers", "pin-center", "#ffffff", "#000000"],
  ["Part labels", "reference", "#192f51", "#edf3ff"],
  ["Values", "value", "#465972", "#b9c9de"],
  ["Package numbers", "package", "#006494", "#68bbff"],
  ["Net names", "net", "#465972", "#b9c9de"],
  ["Annotations", "annotation", "#3b4e69", "#bacce5"],
  ["Notes", "note", "#192f51", "#edf3ff"],
  ["Selected objects", "accent-bright", "#5341ce", "#c5bfff"],
  ["Selection frame", "accent", "#6451de", "#aea1ff"],
  ["Selection shading", "accent-soft", "#7863ff", "#aa9cff"],
  ["Wire preview", "wire-preview", "#007562", "#49e7ba"],
  ["Connection labels", "connection", "#5341ce", "#c5bfff"],
  ["Virtual wires", "guide", "#6451de", "#aea1ff"],
  ["Warnings", "warning", "#b33208", "#ffae6f"],
  ["Optimization targets", "target", "#ab5700", "#ffc467"],
  ["Control objects", "control", "#5341ce", "#c5bfff"],
  ["Library backgrounds", "library", "#fff3c7", "#39352c"],
  ["Hints", "muted", "#50607a", "#b9c9de"],
  ["Marker spans", "marker", "#9d3e66", "#fb9cbd"],
] as const;

export const sources = [
  "#000000", "#800000", "#008000", "#808000", "#000080", "#800080", "#008080", "#c0c0c0",
  "#808080", "#ff0000", "#00ff00", "#ffff00", "#0000ff", "#ff00ff", "#00ffff", "#ffffff",
];

export const shapes = [
  ["Follow schematic", "", ""],
  ["Blueprint", "#124883", "#dfedff"],
  ["Amber", "#794100", "#ffe4ac"],
  ["Fern", "#145940", "#d5f7df"],
];

export const defaults: Scheme[] = [
  { id: "light", name: "White background", mode: "light", colors: roles.map(row => row[2]), mappings: sources },
  { id: "dark", name: "Black background", mode: "dark", colors: roles.map(row => row[3]), mappings: sources },
];

export const followTheme: ColorSchemes = { definitions: [], active: null, autoShape: 0 };

export function available({ definitions }: ColorSchemes)
{
  return definitions.length ? definitions : defaults;
}
