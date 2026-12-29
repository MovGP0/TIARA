import { BoardPrintArtwork, type Layers } from "./BoardPrintArtwork";
import { padBounds } from "./geometry";
import type { Layer, Layout, Package, Point } from "./types";

export interface Camera { spin: number; tilt: number; zoom: number; x: number; y: number }
export const angled = { spin: -22, tilt: 42, zoom: 1, x: 0, y: 0 };
export function face(tilt: number): Layer { return Math.abs(tilt) <= 90 ? "front" : "back"; }

const radians = Math.PI / 180;
const clean = (x: number) => Math.abs(x) < 1e-12 ? 0 : x;

/** Orthographic projection. Rotate in board space, then tilt around screen X.
 * Project the substrate corners at ±half thickness. Copper and printed marks
 * stay in board coordinates, including when viewed from behind. */
export function BoardProjection({ layout, camera, layers, mask, thickness, selected }: {
  layout: Layout; camera: Camera; layers: Layers; mask: string; thickness: number; selected?: Package;
})
{
  const { width, height } = layout;
  const { spin, tilt, zoom, x, y } = camera;
  const side = face(tilt);
  const c = clean(Math.cos(spin * radians)), s = clean(Math.sin(spin * radians));
  const k = clean(Math.cos(tilt * radians)), dz = clean(Math.sin(tilt * radians)) * thickness / 2;
  const offset = side === "front" ? -dz : dz;
  const corners: Point[] = [[0, 0], [width, 0], [width, height], [0, height]];
  const plane = corners.map(([u, v]) => [c * (u - width / 2) - s * (v - height / 2),
    k * (s * (u - width / 2) + c * (v - height / 2))]);
  const span = Math.hypot(width, height, thickness) * 1.08 / zoom;
  // A fixed view volume avoids scale jumps during rotation.
  return <svg role="img" aria-label="PCB layout" viewBox={[-span / 2, -span / 2, span, span].join(" ")}>
    <g transform={"translate(" + x + " " + y + ")"}>
      {plane.map(([u, v], i) =>
      {
        const [p, q] = plane[(i + 1) % 4];
        if ((u - p) * dz <= 0) { return null; }
        return <polygon key={i} data-edge={i} fill={i % 2 ? "#99744b" : "#c79e6c"}
          points={[[u, v - dz], [p, q - dz], [p, q + dz], [u, v + dz]].join(" ")} />;
      })}
      {!!k && <g data-face={side} transform={"matrix(" + [c, s * k, -s, c * k, plane[0][0], plane[0][1] + offset].join(" ") + ")"}>
        <svg width={width} height={height} overflow="hidden">
          <rect width={width} height={height} fill={mask} />
          <BoardPrintArtwork layout={layout} side={side} layers={layers} mono={false} board />
          {selected?.at && <rect data-inspect={selected.reference} {...padBounds(selected)}
            transform={"translate(" + selected.at.join(" ") + ")"} rx="0.35" fill="#fded6a" fillOpacity="0.16"
            stroke="#fff264" strokeWidth="0.16" />}
        </svg>
      </g>}
    </g>
  </svg>;
}
