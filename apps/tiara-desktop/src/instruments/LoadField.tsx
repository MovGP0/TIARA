import { Rsx } from "./Rsx";
import type { LoadSettings } from "./powerTypes";

export function rangeFor({ mode, range }: LoadSettings)
{
  const low = range === "low";
  switch (mode)
  {
    case "cc": return { min: 0, max: low ? 4 : 40, unit: "A", labels: ["0–4 A", "0–40 A"] };
    case "cv": return { min: 0, max: low ? 15 : 150, unit: "V", labels: ["0–15 V", "0–150 V"] };
    case "cr": return { min: range === "high" ? 2 : 0.08, max: low ? 15 : 15000, unit: "Ω", labels: ["0.08–15 Ω", "2 Ω–15 kΩ"] };
    case "cp": return { min: 0, max: 200, unit: "W", labels: [] };
  }
}

export function LoadField({ label, value, min, max, unit = "", change, compact }: {
  label: string; value: number; min: number; max: number; unit?: string;
  change: (next: number) => void; compact?: boolean;
})
{
  return <Rsx view="LoadField" snapshot={{ label, compact: !!compact, value, min, max, unit }}
    send={({ value }: { type: "CommitCommand"; value: number }) => change(value)} />;
}
