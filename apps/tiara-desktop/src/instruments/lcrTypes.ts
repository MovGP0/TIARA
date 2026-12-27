import type { LcrProfile } from "./preferenceTypes";

type Limit = LcrProfile["limits"][number];
type Value = { type: "number"; value: number } | { type: "open" | "short" | "unavailable" };
type Settings = LcrProfile["settings"];
export type LcrControl =
  | { type: "auto" | "function" | "esr" | "dcr" | "model" | "frequency" | "secondary"
    | "hold" | "release" | "record" | "stopRecord" | "null" | "tolerance" | "stopComparison" | "calibrate"
    | "capture" | "cancel" | "reset" }
  | { type: "angle"; value: LcrProfile["angle"] }
  | { type: "representation"; value: LcrProfile["representation"] }
  | { type: "threshold"; degrees: number }
  | { type: "factory"; number: number }
  | { type: "user"; number: number; limits: Limit };

export interface LcrPanel {
  profile: LcrProfile;
  display: {
    function: Settings["function"]; model: Settings["model"]; primary: Value;
    impedance: { real: number; imaginary: number; magnitude: number; phase: number } | null;
    secondary: [Settings["secondary"], Value] | null;
  } | null;
  resolution: number | null;
  hold: "live" | "frozen" | "waiting";
  pending?: boolean;
  recording: "maximum" | "minimum" | "average" | "present" | null;
  samples: number;
  nullReference: number | null;
  comparison:
    | { type: "limits"; value: { type: "factory" | "user"; value: number } }
    | { type: "tolerance"; value: { reference: number; percent: "one" | "five" | "ten" | "twenty" } }
    | null;
  verdict: "low" | "go" | "high" | null;
  factory: readonly Limit[];
  prompt: "open" | "short" | null;
  calibrated: boolean;
}
