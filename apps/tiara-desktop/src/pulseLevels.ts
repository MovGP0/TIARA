import type { PulseLevel } from "./types";

export const pulseLevels: PulseLevel[] = ["low", "high", "dontCare", "highImpedance"];

export const logicDisplay = {
  low: { symbol: "0", name: "low", color: "#1856b6", option: "Low" },
  high: { symbol: "1", name: "high", color: "#bd2334", option: "High" },
  dontCare: { symbol: "X", name: "undefined", color: "#000000", option: "Dontcare (X)" },
  highImpedance: { symbol: "Z", name: "high impedance", color: "#13763b", option: "HighZ (Z)" },
} satisfies Record<PulseLevel, { symbol: string; name: string; color: string; option: string }>;
