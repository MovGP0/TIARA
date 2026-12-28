import type { Mesh, Pad, Point } from "./types";
import { copperContours, stackLayers } from "./footprintDrawing.ts";

type Surface = Mesh["surfaces"][number];
const copper = [0.96, 0.62, 0.2];
const mechanical = [0.48, 0.62, 0.77];
const maxVertices = 300_000;

function layer(diffuse: number[]): Surface
{
  return { positions: [], triangles: [], normals: [], solid: false,
    material: { diffuse, emissive: [0,0,0], specular: [0.28,0.24,0.19], shininess: 0.2, opacity: 1 } };
}

// A convex outline in local Y-up coordinates. Each corner has eight
// segments. Coincident arc ends on circles and slots share one vertex.
function outline([w,h]: Point, radius: number, [dx,dy]: Point = [0,0]): Point[]
{
  const x = w / 2 - radius, y = h / 2 - radius;
  const points: Point[] = [];
  for (let i = 0; i < 4; i++)
  {
    const cx = dx + (i === 0 || i === 3 ? x : -x);
    const cy = -dy + (i < 2 ? y : -y);
    if (!radius) { points.push([cx,cy]); continue; }
    for (let j = 0; j <= 8; j++)
    {
      if (j === 8 && (i % 2 === 0 ? x : y) === 0) { continue; }
      const angle = (8 * i + j) * Math.PI / 16;
      points.push([cx + radius * Math.cos(angle), cy + radius * Math.sin(angle)]);
    }
  }
  return points;
}

function cross(a: Point, b: Point) { return a[0]*b[1] - a[1]*b[0]; }

// Both contours surround the drill centre. Intersect each ray with their
// edge half-planes. Using every corner of both outlines as a ray preserves
// straight edges even for offset pads with different inner and outer shapes.
function radial(contour: Point[])
{
  const sides = contour.map((a,i) =>
  {
    const b = contour[(i+1) % contour.length];
    const distance = cross(a,b);
    if (distance <= 0) { throw new Error("Drill centre lies outside the land."); }
    return { dx: b[0]-a[0], dy: b[1]-a[1], distance };
  });
  return ([x,y]: Point) =>
  {
    let radius = Infinity;
    for (const side of sides)
    {
      const rate = x*side.dy - y*side.dx;
      if (rate > 0) { radius = Math.min(radius, side.distance / rate); }
    }
    return radius;
  };
}

function land(pad: Pad, target: Surface, holeOnly: boolean)
{
  const { size_mm: size, drill_mm: drill, shape, angle, position_mm: [cx,cy] } = pad;
  if (pad.has_shape_overrides) { throw new Error("The copper outline is unverified."); }
  if (![...size, ...(drill ?? [])].every(v => Number.isFinite(v) && v > 0)
    || ![cx,cy,angle,...(pad.offset_mm ?? [])].every(Number.isFinite)) { throw new Error("Invalid dimensions."); }
  let outer: Point[];
  if (holeOnly)
  {
    if (!drill) { throw new Error("Missing mechanical drill."); }
    // The thin outline marks the bore only, without implying a copper ring.
    outer = outline([drill[0]+0.12,drill[1]+0.12], Math.min(...drill)/2+0.06);
  }
  else
  {
    const limit = Math.min(...size)/2;
    const radius = shape === "rect" ? 0 : shape === "oval" || shape === "circle" ? limit
      : shape === "roundrect" ? pad.corner_radius_mm : null;
    if (radius == null || !(radius >= 0 && radius <= limit) || (shape === "circle" && size[0] !== size[1]))
    {
      throw new Error("Unsupported pad outline (" + shape + ").");
    }
    outer = outline(size, radius, pad.offset_mm);
  }
  const theta = (angle%360) * Math.PI/180, cos = Math.cos(theta), sin = Math.sin(theta);
  const position = ([x,y]: Point) => [cx + x*cos - y*sin, -cy + x*sin + y*cos, 0];
  const base = target.positions.length;
  if (!drill)
  {
    target.positions.push(...outer.map(position));
    for (let i=2; i<outer.length; i++) { target.triangles.push([base,base+i-1,base+i]); }
    return;
  }
  const inner = outline(drill, Math.min(...drill)/2);
  const edge = radial(outer), opening = radial(inner);
  const angles = outer.concat(inner).map(([x,y]) => (Math.atan2(y,x)+2*Math.PI)%(2*Math.PI)).sort((a,b) => a-b);
  const rays = angles.filter((v,i) => (!i || v-angles[i-1] > 1e-10) && v-angles[0] < 2*Math.PI-1e-10);
  const ring: number[][] = [];
  for (const a of rays)
  {
    const ray: Point = [Math.cos(a),Math.sin(a)];
    const r = edge(ray), d = opening(ray);
    if (!Number.isFinite(r) || !Number.isFinite(d) || r <= d + 1e-10) { throw new Error("Drill meets the land boundary."); }
    for (const distance of [r,d]) { ring.push(position([distance*ray[0],distance*ray[1]])); }
  }
  target.positions.push(...ring);
  for (let i=0; i<ring.length; i+=2)
  {
    const a=base+i, b=base+(i+2)%ring.length;
    target.triangles.push([a,b,b+1],[a,b+1,a+1]);
  }
}

export function padGeometry(pads: Pad[])
{
  const layers = stackLayers(pads);
  const copperGroups = new Map<string, { surface: Surface; layers: string[] }>();
  const holes = layer(mechanical);
  // Keep the assembly's buffers and bounds fixed while isolating faces.
  // Ordinary pads sharing an outline across layers need only one mesh.
  function group(pad: Pad)
  {
    const names = layers.length ? pad.layers.filter(l => l.endsWith(".Cu")) : [];
    const key = names.join(",");
    let entry = copperGroups.get(key);
    if (!entry)
    {
      entry = { surface: layer(copper), layers: names };
      copperGroups.set(key, entry);
    }
    return entry.surface;
  }
  const warnings: string[] = [];
  let omitted = 0, vertices = 0;
  const missingRings: string[] = [];
  function warn(id: string, why: unknown)
  {
    if (omitted++ < 4) { warnings.push("Pad " + id + " omitted. " + (why instanceof Error ? why.message : String(why))); }
  }
  for (const [index,pad] of pads.entries())
  {
    const contours = copperContours(pad);
    if (vertices + holes.positions.length + 144 * contours.length > maxVertices)
    {
      warnings.push("Pad preview limit reached. " + (pads.length-index) + " remaining pads omitted.");
      break;
    }
    const id = pad.number || "#" + (index+1);
    let guide = pad.kind === "np_thru_hole";
    let rendered = false;
    for (const contour of contours)
    {
      if (pad.kind === "np_thru_hole" || !contour.layers.some(l => l.endsWith(".Cu"))) { continue; }
      const { drill_mm: drill, size_mm: size } = contour;
      const name = pad.copper_faces?.length ? id + " on " + contour.layers[0] : id;
      if (pad.kind === "thru_hole" && contour.shape === "circle" && size[0] === size[1]
        && drill !== null && drill[0] === drill[1] && drill[0] >= size[0]
        && (contour.offset_mm ?? [0,0]).every(v => v === 0))
      {
        missingRings.push(name);
        guide = true;
        continue;
      }
      try
      {
        const target = group(contour);
        const before = target.positions.length;
        land(contour, target, false);
        vertices += target.positions.length - before;
        rendered = true;
      }
      catch (why) { warn(name, why); }
    }
    if (!rendered && (guide || (pad.copper_faces?.length && pad.drill_mm)))
    {
      try { land({ ...pad, has_shape_overrides: false }, holes, true); }
      catch (why) { warn(id, why); }
    }
  }
  if (omitted > 4) { warnings.push((omitted-4) + " additional pads omitted."); }
  if (missingRings.length)
  {
    const ids = missingRings.slice(0,4).join(", ") + (missingRings.length > 4 ? "…" : "");
    warnings.push("Drill only for " + ids + ". No copper annulus remains at the specified diameter.");
  }
  const groups = [...copperGroups.values()].filter(g => g.surface.triangles.length);
  if (holes.triangles.length) { groups.push({ surface: holes, layers: [] }); }
  return { surfaces: groups.map(g => g.surface), surfaceLayers: groups.map(g => g.layers), layers,
    warnings, hasHoles: !!holes.triangles.length };
}
