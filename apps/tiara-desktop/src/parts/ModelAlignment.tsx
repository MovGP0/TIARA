import { useEffect, useMemo, useState } from "react";
import { partsLibrary } from "../bridge";
import { checkBudget } from "./AssemblyPreview";
import { Viewport } from "./ModelPreview";
import { hasVisibleFaces } from "./modelRenderer";
import { distance, millimetres, type Distance } from "./ModelUnits";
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
  const [axis,setAxis] = useState(0);
  const [size,setSize] = useState("");
  useEffect(() => { setSize(""); },[changes,unit,axis]);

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

  if (!allow) { return <div className="fe-replace">
    <button type="button" disabled={!verified || !path} onClick={() => setAllow(true)}>Preview alignment</button>
    <span>Read this model reference</span>
  </div>; }
  if (verified && verified.models[model]?.path !== path) { return <p role="alert">Check the model reference in KiCad source.</p>; }
  if (error) { return <p role="alert">{error}</p>; }
  const extent = result ? distance(result.size[axis],unit) : 0;
  const ratio = millimetres(Number(size),unit)/(result?.size[axis] ?? 0);
  return <section className="fe-alignment" aria-label="3D alignment">
    {loading && verified && <p role="status">Checking model alignment…</p>}
    {result && <div hidden={loading || !verified}>
      <div className="fe-heading"><strong>3D alignment</strong>
        <span>{result.hasPads ? "Pads at Z = 0" : "No pad guides"}</span></div>
      <Viewport mesh={result.mesh} hidden={hidden} label="Model and footprint pads" fail={setError}/>
      <div className="fe-model-size">
        <span>Size {result.size.map(v => +distance(v,unit).toPrecision(6)).join(" × ")} {unit}</span>
        <span>Min Z {+distance(result.bottom,unit).toPrecision(6)} {unit}</span>
      </div>
      <div className="fe-row fe-resize">
        <select aria-label="Size axis" value={axis} onChange={event => setAxis(Number(event.target.value))}>
          {["X","Y","Z"].map((axis,i) => <option value={i} key={i} disabled={!result.size[i]}>{axis} size</option>)}
        </select>
        <input aria-label={"Target size ("+unit+")"} type="number" step="any" min="0"
          placeholder={String(+extent.toPrecision(6))} value={size} onChange={event => setSize(event.target.value)} />
        <span>{unit}</span>
        <button type="button" disabled={!Number.isFinite(ratio) || ratio <= 0}
          title="Resize all axes to match the selected extent after rotation" onClick={() => scaleBy(ratio)}>Scale uniformly</button>
      </div>
      {result.hidden && <p>This model is hidden by default. It is shown here for alignment.</p>}
      {result.warnings.map((message,i) => <p role="alert" key={i}>{message}</p>)}
    </div>}
  </section>;
}
