import { useEffect, useMemo, useState, type ReactNode } from "react";
import { partsLibrary } from "../bridge";
import { Viewport } from "./ModelPreview";
import { hasVisibleFaces } from "./modelRenderer";
import { padGeometry } from "./padGeometry";
import { belongs } from "./footprintDrawing";
import type { Footprint, Mesh } from "./types";

type Props = { id: number; footprint: Footprint; rotation?: number };
type Group = { index: number; surfaces: Mesh["surfaces"] };
const padsIndex = -1;
const maxModels = 32;

export function checkBudget(groups: Group[], model: Mesh)
{
  let vertices = 0, triangles = 0, surfaces = 0;
  for (const group of [...groups, model])
  {
    for (const surface of group.surfaces)
    {
      vertices += surface.positions.length;
      triangles += surface.triangles.length;
      surfaces++;
    }
  }
  if (vertices > 600_000 || triangles > 300_000 || surfaces > 8192)
  {
    throw new Error("Assembly too large. Preview this model separately.");
  }
}

function Assembly({ id, footprint, rotation = 0 }: Props)
{
  // Board pad angles are absolute. Model transforms and pad centers are local.
  const pads = useMemo(() => padGeometry(rotation
    ? footprint.pads.map(p => ({ ...p, angle: p.angle - rotation }))
    : footprint.pads), [footprint, rotation]);
  const [layer, setLayer] = useState("all");
  const [groups, setGroups] = useState<Group[]>(() => pads.surfaces.length
    ? [{ index: padsIndex, surfaces: pads.surfaces }] : []);
  const [visible, setVisible] = useState(() => new Set([padsIndex, ...footprint.models
    .slice(0, maxModels).flatMap((model,i) => model.visible ? [i] : [])]));
  const [errors, setErrors] = useState(new Map<number,string>());
  const [failure, setFailure] = useState("");
  const loaded = new Set(groups.map(g => g.index));
  // Once decoding starts, finish and cache this reference even when it
  // is unchecked. Rapid toggles must not start overlapping native decodes.
  const [loading, setLoading] = useState<number>();
  const next = loading ?? [...visible].find(i => i !== padsIndex && !loaded.has(i) && !errors.has(i));

  // Decode one file at a time through the same native resolver as the
  // individual previews. Never send a file path from the browser.
  useEffect(() =>
  {
    if (next === undefined || failure) { return; }
    let active = true;
    async function load(index: number)
    {
      try
      {
        setLoading(index);
        const model = await partsLibrary.previewModel(id,index);
        if (!active) { return; }
        if (!model.surfaces.some(hasVisibleFaces)) { throw new Error("This model is fully transparent."); }
        checkBudget(groups, model);
        setGroups(current => [...current, { index, surfaces: model.surfaces }]);
      }
      catch (why)
      {
        if (active) { setErrors(current => new Map(current).set(index, why instanceof Error ? why.message : String(why))); }
      }
      finally { if (active) { setLoading(undefined); } }
    }
    const timer = setTimeout(() => void load(next), 0);
    return () => { active = false; clearTimeout(timer); };
  }, [next, id, groups, failure]);

  const mesh = useMemo(() => ({ visible: true, surfaces: groups.flatMap(g => g.surfaces) }), [groups]);
  const hidden = useMemo(() =>
  {
    const indices = new Set<number>();
    let index = 0;
    for (const group of groups)
    {
      for (let n=0; n<group.surfaces.length; n++)
      {
        const layers = group.index === padsIndex ? pads.surfaceLayers[n] : undefined;
        if (!visible.has(group.index) || (layer !== "all" && layers?.length && !belongs(layers,layer)))
        {
          indices.add(index);
        }
        index++;
      }
    }
    return indices;
  }, [visible,groups,pads,layer]);

  function toggle(index: number)
  {
    setVisible(current =>
    {
      const updated = new Set(current);
      if (updated.has(index)) { updated.delete(index); }
      else { updated.add(index); }
      return updated;
    });
  }

  return <div className="assembly" role="group" aria-label="Footprint assembly">
    {failure ? <p role="alert">{failure}</p> : mesh.surfaces.length > 0 &&
      <Viewport mesh={mesh} hidden={hidden} label="Assembled footprint" fail={setFailure} />}
    {!failure && next === undefined && hidden.size === mesh.surfaces.length &&
      <p role="status">No visible geometry. Select {pads.layers.length > 0 ? "pads, another copper layer" : "pads"} or a model below.</p>}
    <div className="assembly-layers">
      {pads.surfaces.length > 0 && <label>
        <input type="checkbox" checked={visible.has(padsIndex)} onChange={() => toggle(padsIndex)} />
        <span>Pads {pads.hasHoles && "and drill guides"}</span>
      </label>}
      {!!pads.layers.length && <label>Copper layer
        <select value={layer} onChange={event => setLayer(event.target.value)} disabled={!visible.has(padsIndex)}>
          <option value="all">All copper</option>
          {pads.layers.map(name => <option key={name}>{name}</option>)}
        </select>
      </label>}
      {footprint.models.slice(0,maxModels).map((model,index) =>
      {
        const error = errors.get(index);
        const name = model.path.split(/[\\/]/).at(-1) || model.path;
        return <div key={index}>
          <label title={model.path}>
            <input type="checkbox" checked={visible.has(index)} onChange={() => toggle(index)} />
            <span>{index+1} · {name}</span>
            {!model.visible && <small>Hidden by default</small>}
            {next === index && !failure && <small role="status">Loading…</small>}
          </label>
          {error && visible.has(index) && <p role="alert">{error} <button type="button" aria-label={"Retry model " + (index+1)}
            onClick={() => setErrors(current => { const updated = new Map(current); updated.delete(index); return updated; })}>Retry</button></p>}
        </div>;
      })}
    </div>
    {footprint.models.length > maxModels && <p role="alert">Only the first {maxModels} model references are included.</p>}
    {pads.warnings.map((warning,i) => <p role="alert" key={i}>{warning}</p>)}
    {pads.surfaces.length > 0 && <small>All copper layers share the mounting plane at Z = 0 mm.{pads.hasHoles && " Blue outlines mark drills without displayed copper."}</small>}
  </div>;
}

export function AssemblyPreview({ id, footprint, rotation, children }: Props & { children: ReactNode })
{
  const [open,setOpen] = useState(false);
  if (!footprint.models.length && !footprint.pads.length) { return children; }
  return <div className="assembly-preview">
    <button type="button" aria-expanded={open} onClick={() => setOpen(!open)}>
      {open ? "Close assembly" : "Preview assembly"}
    </button>
    {open ? <Assembly id={id} footprint={footprint} rotation={rotation} /> : children}
  </div>;
}
