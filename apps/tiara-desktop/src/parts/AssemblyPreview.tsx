import { useMemo, useState, type ReactNode } from "react";
import { Rsx } from "../instruments/Rsx";
import { partsLibrary } from "../bridge";
import { Viewport } from "./ModelPreview";
import { hasVisibleFaces } from "./modelRenderer";
import { padGeometry } from "./padGeometry";
import type { Footprint, Mesh } from "./types";

type Props = { id: number; footprint: Footprint; rotation?: number };
type Group = { index: number; surfaces: Mesh["surfaces"] };
const padsIndex = -1;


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
  const [groups, setGroups] = useState<Group[]>(() => pads.surfaces.length
    ? [{ index: padsIndex, surfaces: pads.surfaces }] : []);
  const [failure, setFailure] = useState("");
  const [response, setResponse] = useState<ModelResponse>();
  const [hidden, setHidden] = useState<ReadonlySet<number>>(() => new Set());
  const mesh = useMemo(() => ({ visible: true, surfaces: groups.flatMap(g => g.surfaces) }), [groups]);

  // Keep the native meshes and WebGL buffers out of the serialized view.
  async function dispatch(command: AssemblyCommand)
  {
    if ("hidden" in command) { return setHidden(new Set(command.hidden)); }
    const { index, sequence } = command.load;
    try
    {
      const model = await partsLibrary.previewModel(id, index);
      if (!model.surfaces.some(hasVisibleFaces)) { throw new Error("This model is fully transparent."); }
      checkBudget(groups, model);
      setGroups(current => [...current, { index, surfaces: model.surfaces }]);
      setResponse({ sequence, index });
    }
    catch (why) { setResponse({ sequence, index, error: why instanceof Error ? why.message : String(why) }); }
  }
  return <Rsx view="AssemblyScene" send={dispatch} snapshot={{
    models: footprint.models, layers: pads.layers, surfaceLayers: pads.surfaceLayers, hasHoles: pads.hasHoles,
    warnings: pads.warnings, groups: groups.map(group => ({ index: group.index, count: group.surfaces.length })),
    response, failure,
  }} slots={{
    viewport: <Viewport mesh={mesh} hidden={hidden} label="Assembled footprint" fail={setFailure} />,
  }} />;
}

type ModelResponse = { sequence: number; index: number; error?: string };
type AssemblyCommand = { hidden: number[] } | { load: { sequence: number; index: number } };

export function AssemblyPreview({ id, footprint, rotation, children }: Props & { children: ReactNode })
{
  if (!footprint.models.length && !footprint.pads.length) { return children; }
  return <Rsx key={id} view="AssemblyPreview" snapshot={{}} slots={{
    assembly: <Assembly id={id} footprint={footprint} rotation={rotation} />,
    children,
  }} />;
}
