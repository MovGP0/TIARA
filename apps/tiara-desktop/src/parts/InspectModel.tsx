import { useState } from "react";
import { Rsx } from "../instruments/Rsx";
import { partsLibrary } from "../bridge";
import { ModelPreview } from "./ModelPreview";
import type { ModelInspection } from "./types";

type State = { status: "idle" | "loading" } | { status: "error"; message: string }
  | { status: "ready"; summary: ModelInspection };

// Each model owns its request. The inspector is remounted for a new footprint,
// so late responses cannot replace a different model's summary.
export function InspectModel({ footprint, index, path }: { footprint: number; index: number; path: string })
{
  const [state, setState] = useState<State>({ status: "idle" });
  async function inspect()
  {
    setState({ status: "loading" });
    try { setState({ status: "ready", summary: await partsLibrary.inspectModel(footprint, index) }); }
    catch (why) { setState({ status: "error", message: String(why) }); }
  }
  const display = state.status !== "ready" ? state : { status: "ready", summary: {
    format: state.summary.format, bytes: state.summary.bytes.toLocaleString(),
    counts: state.summary.counts.map(([label, count]) => [label, count.toLocaleString()]),
  } };
  return <Rsx view="InspectModelView" snapshot={{ index, path, state: display }} send={inspect}
    slots={{ preview: <ModelPreview footprint={footprint} index={index} /> }} />;
}
