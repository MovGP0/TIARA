import { useLayoutEffect, useRef } from "react";
import { padBounds, padCenter } from "./geometry";
import type { DrcIssue, Land, Layout, Package, Point } from "./types";
import "./drc.css";

const categories = {
  placement: "Placement", edge: "Board edge", width: "Track width", dangling: "Open end",
  collision: "Collision", clearance: "Clearance", unrouted: "Unrouted", incomplete: "Incomplete",
};

type Box = { x: number; y: number; width: number; height: number };
export interface Review { index: number; issue?: DrcIssue }

function landBox(part: Package, pad: Land, back: boolean): Box
{
  const face = back ? pad.stack?.back : undefined;
  const [cx, cy] = padCenter(part, pad);
  const a = (part.rotation + pad.angle) * Math.PI / 180;
  const c = Math.cos(a), s = Math.sin(a);
  const [dx, dy] = face?.offset ?? [0, 0];
  const [w, h] = face?.size ?? pad.size;
  const width = w * Math.abs(c) + h * Math.abs(s) + 0.6;
  const height = w * Math.abs(s) + h * Math.abs(c) + 0.6;
  return { x: cx + dx * c - dy * s - width / 2, y: cy + dx * s + dy * c - height / 2, width, height };
}

// A net may have thousands of sites. Reuse the canvas's net highlighting and
// accumulate its extent in one pass. Draw individual markers only for faults.
export function locate(layout: Layout, issue: DrcIssue)
{
  let left = Infinity, top = Infinity, right = -Infinity, bottom = -Infinity;
  const boxes: Box[] = [], lines: Point[][] = [], points: Point[] = [];
  function include({ x, y, width, height }: Box)
  {
    left = Math.min(left, x); top = Math.min(top, y);
    right = Math.max(right, x + width); bottom = Math.max(bottom, y + height);
  }
  function around([x, y]: Point, radius: number)
  {
    include({ x: x - radius, y: y - radius, width: radius * 2, height: radius * 2 });
  }
  if (issue.kind === "unrouted" && issue.net)
  {
    for (const part of layout.parts)
    {
      if (!part.at) { continue; }
      for (const pad of part.pads)
      {
        if (pad.net !== issue.net) { continue; }
        include(landBox(part, pad, false));
        if (pad.stack) { include(landBox(part, pad, true)); }
      }
    }
    for (const track of layout.tracks)
    {
      if (track.net === issue.net) { for (const point of track.points) { around(point, track.width / 2); } }
    }
  }
  for (const target of issue.targets)
  {
    if ("track" in target)
    {
      const track = layout.tracks[target.track];
      if (!track) { continue; }
      if (target.point !== undefined)
      {
        const point = track.points[target.point];
        if (point) { points.push(point); around(point, Math.max(0.7, track.width)); }
        continue;
      }
      const line = target.segment === undefined ? track.points : track.points.slice(target.segment, target.segment + 2);
      lines.push(line);
      for (const point of line) { around(point, track.width / 2); }
    }
    else
    {
      const part = layout.parts.find(item => item.reference === target.reference);
      if (!part?.at) { continue; }
      const pad = target.pad === undefined ? undefined : part.pads[target.pad];
      if (pad) { boxes.push(landBox(part, pad, issue.layer === "back")); }
      else
      {
        const box = padBounds(part);
        boxes.push({ ...box, x: box.x + part.at[0], y: box.y + part.at[1] });
      }
    }
  }
  for (const box of boxes) { include(box); }
  if (!Number.isFinite(left)) { return undefined; }
  const { width, height } = layout;
  const margin = 0.11 * Math.max(width, height);
  const zoom = Math.min(64, (width + margin) / (right - left + 4), (height + margin) / (bottom - top + 4));
  const pan: Point = [(left + right - width) / 2, (top + bottom - height) / 2];
  return { boxes, lines, points, pan, zoom: Math.max(0.5, zoom) };
}

export function DrcMarkers({ focus }: { focus: ReturnType<typeof locate> })
{
  if (!focus) { return null; }
  return <g className="pcb-drc-markers" pointerEvents="none" stroke="#fff478" fill="none" strokeWidth="2.5">
    {focus.boxes.map((box, i) => <rect key={i} {...box} rx="0.22" vectorEffect="non-scaling-stroke" />)}
    {focus.lines.map((line, i) => <polyline key={i} points={line.join(" ")} vectorEffect="non-scaling-stroke" />)}
    {focus.points.map(([cx, cy], i) => <circle key={i} cx={cx} cy={cy} r="0.5" vectorEffect="non-scaling-stroke" />)}
  </g>;
}

export function DrcResults({ issues, review, select, finish, unplaced }: {
  issues: DrcIssue[]; review: Review; select: (index: number) => void; finish: () => void; unplaced?: string;
})
{
  const panel = useRef<HTMLElement>(null);
  useLayoutEffect(() =>
  {
    (panel.current?.querySelector<HTMLButtonElement>('[aria-pressed=true]') ?? panel.current?.querySelector("button"))?.focus();
  }, []);
  return <section ref={panel} className="pcb-inspector pcb-drc" aria-label="DRC results">
    <div>
      <h3>Design rule check <span>F7</span></h3>
      <strong>{issues.length ? issues.length + (issues.length === 1 ? " result" : " results") : "No problems found"}</strong>
      <small>Checks pad placement, copper clearance, track width and connections.</small>
      {!!issues.length && <small>Select a result to inspect it. Use ↑ and ↓ to step through the list.</small>}
    </div>
    <div className="pcb-drc-list" onKeyDown={event =>
    {
      if (!["ArrowDown", "ArrowUp"].includes(event.key)) { return; }
      event.preventDefault();
      const next = Math.max(0, Math.min(issues.length - 1, review.index + (event.key === "ArrowUp" ? -1 : 1)));
      event.currentTarget.querySelectorAll("button")[next]?.focus();
      select(next);
    }}>
      {issues.map((item, index) => <button key={index} aria-pressed={review.index === index} onClick={() => select(index)}>
        <strong>{categories[item.kind]}</strong>
        {item.layer && <span>{item.layer === "front" ? "Front" : "Back"}</span>}
        <div>{item.message}</div>
      </button>)}
    </div>
    <div>{unplaced && <small>{unplaced} has no board position. Return to the editor and choose Place.</small>}
      <button onClick={finish}>Return to editing</button>
    </div>
  </section>;
}
