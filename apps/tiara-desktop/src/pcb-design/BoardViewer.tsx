import { useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import { useModal, trapFocus } from "../shared/modal";
import { angled, BoardProjection, face, type Camera } from "./BoardProjection";
import { padCenter, xy } from "./geometry";
import { format } from "./rules";
import type { Layout } from "./types";
import "./board-viewer.css";

const layers = { silk: true, copper: true, assembly: true, holes: true, outline: false, mirror: false };
const labels = { copper: "Copper", holes: "Drill holes", silk: "Silkscreen", assembly: "Assembly" };
const masks = { Green: "#14634e", Blue: "#184a79", Red: "#8d3439", Black: "#292f38" };
const views = { Front: { ...angled, spin: 0, tilt: 0 }, Angled: angled, Back: { ...angled, spin: 180, tilt: 180 } };
const angle = (n: number) => ((Math.round(n) % 360 + 540) % 360) - 180;
const scale = (z: number) => Math.min(32, Math.max(0.25, z));
type Drag = { id: number; x: number; y: number; start: Camera; mode: "spin" | "zoom" | "pan" };

export function BoardViewer({ layout, name, onClose }: { layout: Layout; name: string; onClose: () => void })
{
  const ref = useModal(".pcb-orbit");
  const drag = useRef<Drag | null>(null);
  const [camera, setCamera] = useState(angled);
  const [mask, setMask] = useState(masks.Green);
  const [thickness, setThickness] = useState(1.6);
  const [visible, setVisible] = useState({ front: layers, back: layers });
  const [reference, select] = useState("");
  const side = face(camera.tilt);
  const selected = layout.parts.find(part => part.reference === reference);
  const placed = layout.parts.filter(p => p.at).length;
  const count = layout.tracks.filter(t => (t.layer ?? "front") === side).length;
  const span = Math.hypot(layout.width, layout.height, thickness) * 1.08;

  function zoom(factor: number)
  {
    setCamera(current => ({ ...current, zoom: scale(current.zoom * factor) }));
  }
  function fit() { setCamera({ ...camera, zoom: 1, x: 0, y: 0 }); }
  function start(event: PointerEvent<HTMLDivElement>)
  {
    if (!event.isPrimary || event.button > 2) { return; }
    event.currentTarget.focus();
    event.currentTarget.setPointerCapture(event.pointerId);
    drag.current = { id: event.pointerId, x: event.clientX, y: event.clientY, start: camera,
      mode: event.button === 2 ? "zoom" : event.shiftKey || event.button === 1 ? "pan" : "spin" };
  }
  function move(event: PointerEvent<HTMLDivElement>)
  {
    if (drag.current?.id !== event.pointerId) { return; }
    const { x, y, start, mode } = drag.current;
    const dx = event.clientX - x, dy = event.clientY - y;
    const viewport = event.currentTarget;
    const units = span / (Math.min(viewport.clientWidth, viewport.clientHeight) * start.zoom);
    if (mode === "pan") { setCamera({ ...start, x: start.x + dx * units, y: start.y + dy * units }); }
    else if (mode === "zoom") { setCamera({ ...start, zoom: scale(start.zoom * Math.exp(-dy / 160)) }); }
    else { setCamera({ ...start, spin: angle(start.spin + dx / 2), tilt: angle(start.tilt - dy / 2) }); }
  }
  function keyboard(event: KeyboardEvent<HTMLDivElement>)
  {
    switch (event.key)
    {
      case "ArrowUp": setCamera({ ...camera, tilt: angle(camera.tilt + 5) }); break;
      case "ArrowDown": setCamera({ ...camera, tilt: angle(camera.tilt - 5) }); break;
      case "ArrowLeft": setCamera({ ...camera, spin: angle(camera.spin - 5) }); break;
      case "ArrowRight": setCamera({ ...camera, spin: angle(camera.spin + 5) }); break;
      case "+": case "=": zoom(1.25); break;
      case "-": zoom(0.8); break;
      case "Home": fit(); break;
      default: return;
    }
    event.preventDefault();
  }
  return <dialog ref={ref} className="workbench-dialog pcb-viewer" aria-label="PCB Viewer"
    onCancel={event => { event.preventDefault(); onClose(); }}
    onKeyDown={event =>
    {
      event.stopPropagation();
      trapFocus(event, ref.current!);
      if (event.key === "Escape" || event.key === "F3")
      {
        event.preventDefault();
        if (!event.repeat) { onClose(); }
      }
    }}>
    <header><h2>PCB Viewer <span>{name}</span></h2>
      <button aria-label="Close PCB Viewer" onClick={onClose}>×</button></header>
    <div className="pcb-view-content">
      <section>
        <div className="pcb-view-tools">
          {Object.entries(views).map(([label, preset]) => <button key={label} onClick={() => setCamera(preset)}
            aria-pressed={angle(preset.spin) === angle(camera.spin) && angle(preset.tilt) === angle(camera.tilt)}>{label}</button>)}
          <span />
          <button aria-label="Zoom out" disabled={camera.zoom <= 0.25} onClick={() => zoom(0.8)}>−</button>
          <output>{Math.round(camera.zoom * 100)}%</output>
          <button aria-label="Zoom in" disabled={camera.zoom >= 32} onClick={() => zoom(1.25)}>+</button>
          <button onClick={fit}>Fit</button>
        </div>
        <div className="pcb-orbit" tabIndex={0} role="group" aria-label="Rotate board" onKeyDown={keyboard}
          onPointerDown={start} onPointerMove={move} onLostPointerCapture={() => { drag.current = null; }}
          onContextMenu={event => event.preventDefault()} onWheel={event => zoom(Math.exp(-event.deltaY * 0.002))}>
          <BoardProjection layout={layout} camera={camera} layers={visible[side]} mask={mask} thickness={thickness} selected={selected} />
        </div>
        <div className="pcb-view-stats">
          <span>{format(layout.width)} × {format(layout.height)} mm · {placed} of {layout.parts.length} placed</span>
          <span>Spin {camera.spin}° · Tilt {camera.tilt}°</span>
        </div>
      </section>
      <aside>
        <section>
          <h3>{Math.abs(camera.tilt) === 90 ? "Edge view" : side === "front" ? "Front layers" : "Back layers"}</h3>
          {(Object.keys(labels) as (keyof typeof labels)[]).map(key =>
            <label key={key}><input type="checkbox" checked={visible[side][key]} disabled={Math.abs(camera.tilt) === 90}
              onChange={event => setVisible({ ...visible, [side]: { ...visible[side], [key]: event.target.checked } })} />
              {labels[key]}{key === "copper" && <small>{count} tracks</small>}</label>)}
        </section>
        <section>
          <h3>Appearance</h3>
          <label>Mask<select value={mask} onChange={event => setMask(event.target.value)}>
            {Object.entries(masks).map(([label, color]) => <option key={label} value={color}>{label}</option>)}
          </select></label>
          <label>Thickness <small>{format(thickness)} mm</small>
            <input type="range" min="0.2" max="4" step="0.1" value={thickness} onChange={event => setThickness(event.target.valueAsNumber)} />
          </label>
          <small>Preview only. Thickness and color do not change the board.</small>
        </section>
        <section>
          <h3>Inspect footprint</h3>
          <select aria-label="Inspect footprint" value={reference} onChange={event => select(event.target.value)}>
            <option value="">All components</option>
            {layout.parts.map(part => <option key={part.reference} value={part.reference}>
              {part.reference} · {part.value}{!part.at && " (unplaced)"}</option>)}
          </select>
          {selected && <>
            <strong>{selected.footprint}</strong>
            <small>{selected.at ? xy(selected.at) + " · " + selected.rotation + "°" : "Unplaced"}</small>
            <table><thead><tr><th>Pin</th><th>Net</th><th>Board position</th></tr></thead>
              <tbody>{selected.pads.map((pad, i) => <tr key={i}>
                <td>{pad.number || "—"}</td><td>{pad.net ?? "—"}</td><td>{selected.at ? xy(padCenter(selected, pad)) : "—"}</td>
              </tr>)}</tbody>
            </table>
          </>}
        </section>
      </aside>
    </div>
    <footer>Drag or use arrows to rotate · Wheel or right-drag to zoom · Shift-drag to pan · Home to fit</footer>
  </dialog>;
}
