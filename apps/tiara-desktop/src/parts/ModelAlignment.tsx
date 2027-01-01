import { useEffect, useMemo, useState } from "react";
import { partsLibrary } from "../bridge";
import { checkBudget } from "./AssemblyPreview";
import { Viewport } from "./ModelPreview";
import { hasVisibleFaces } from "./modelRenderer";
import { Rsx } from "../instruments/Rsx";
import type { Distance } from "./ModelUnits";
import { padGeometry } from "./padGeometry";
import type { Footprint, FootprintChange, Mesh, Point } from "./types";

type Props = {
  id: number; revision: number; changes: FootprintChange[]; origin?: Point; attachments?: number[];
  model: number; path: string; verified?: Footprint; unit: Distance; scaleBy: (factor:number) => void;
};

function assembly(footprint: Footprint, model: Mesh)
{
  if (!model.surfaces.some(hasVisibleFaces)) { throw new Error("This model is fully transparent."); }
  const pads = padGeometry(footprint.pads);
  checkBudget([{index:-1,surfaces:pads.surfaces}],model);
  const low = [Infinity,Infinity,Infinity], high = [-Infinity,-Infinity,-Infinity];
  for (const surface of model.surfaces)
  {
    for (const point of surface.positions)
    {
      for (let i=0; i<3; i++)
      {
        low[i] = Math.min(low[i],point[i]);
        high[i] = Math.max(high[i],point[i]);
      }
    }
  }
  return {
    mesh: { visible: true, surfaces: [...model.surfaces,...pads.surfaces] },
    size: high.map((value,i) => value-low[i]), bottom: low[2], warnings: pads.warnings,
    hasPads: !!pads.surfaces.length, hidden: !model.visible,
  };
}

// A new path remounts this component, so consent to load an external model
// cannot carry over to another reference edited in the source or fields.
export function ModelAlignment({id,revision,changes,origin,attachments,model,path,verified,unit,scaleBy}: Props)
{
  const [allow,setAllow] = useState(path.startsWith("kicad-embed://"));
  const [result,setResult] = useState<ReturnType<typeof assembly>>();
  const [error,setError] = useState("");
  const [loading,setLoading] = useState(true);
  const hidden = useMemo(() => new Set<number>(),[]);
  const [generation, setGeneration] = useState(0);
  useEffect(() => { setGeneration(value => value + 1); }, [changes]);

  useEffect(() => {
    setLoading(true);
    setError("");
    if (!allow || !verified || verified.models[model]?.path !== path) { return; }
    let active = true;
    const timer = setTimeout(() => {
      void partsLibrary.previewFootprintAlignment(id,revision,changes,origin,attachments,model)
        .then(mesh => { if (active) { setResult(assembly(verified,mesh)); } })
        .catch(why => { if (active) { setResult(undefined); setError(String(why)); } })
        .finally(() => { if (active) { setLoading(false); } });
    }, 100);
    return () => { active = false; clearTimeout(timer); };
  },[id,revision,changes,origin,attachments,model,path,allow,verified]);

  const reference = !verified || !path ? "pending" : verified.models[model]?.path === path ? "verified" : "changed";
  const bounds = result && { ...result, mesh: undefined };
  return <Rsx<"Allow" | { Resize: number }> view="ModelAlignmentView"
    snapshot={{ allow, reference, loading, error, unit, revision: generation, result: bounds }}
    send={command => command === "Allow" ? setAllow(true) : scaleBy(command.Resize)}
    slots={{ viewport: result && <Viewport mesh={result.mesh} hidden={hidden} label="Model and footprint pads" fail={setError} /> }} />;
}
