import { Rsx } from "./Rsx";

export function LoadField({ label, value, min, max, unit = "", change, compact }: {
  label: string; value: number; min: number; max: number; unit?: string;
  change: (next: number) => void; compact?: boolean;
})
{
  return <Rsx view="LoadField" snapshot={{ label, compact: !!compact, value, min, max, unit }}
    send={({ value }: { type: "CommitCommand"; value: number }) => change(value)} />;
}
