import { useState } from "react";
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
  const loading = state.status === "loading";
  const result = state.status === "ready" ? state.summary : null;
  return <div className="model-inspection">
    <button type="button" aria-label={"Inspect 3D model " + (index + 1)}
      disabled={loading} onClick={() => void inspect()}>
      {loading ? "Inspecting…" : result ? "Inspect again" : "Inspect 3D model"}
    </button>
    {/\.(wrl|vrml|x3d|step|stp|stl|skp)$/i.test(path) && <ModelPreview footprint={footprint} index={index} />}
    {state.status === "error" && <p role="alert">{state.message}</p>}
    {result && <div role="status">
      <strong>{result.format}</strong> · {result.bytes.toLocaleString()} bytes
      <dl>{result.counts.map(([label, count]) =>
        <div key={label}><dt>{label}</dt><dd>{count.toLocaleString()}</dd></div>)}</dl>
      <small>File structure only. Geometry and fit are unverified. External references stay unopened.</small>
    </div>}
  </div>;
}
