import { useLayoutEffect, useRef, useState } from "react";
import { partsLibrary } from "../bridge";
import { createRenderer, hasVisibleFaces } from "./modelRenderer";
import type { Mesh } from "./types";

const home = { yaw: 0.7, pitch: 0.6, zoom: 1 };

export function Viewport({ mesh, label, hidden, fail }: {
  mesh: Mesh; label: string; hidden?: ReadonlySet<number>; fail: (why: string) => void;
})
{
  const canvas = useRef<HTMLCanvasElement>(null);
  const drag = useRef<{ id: number; x: number; y: number } | null>(null);
  const view = useRef(home);
  const masked = useRef(hidden);
  const renderer = useRef<ReturnType<typeof createRenderer> | null>(null);
  const [percent, setPercent] = useState(100);

  function change(delta: Partial<typeof home>)
  {
    const next = { ...view.current, ...delta };
    next.pitch = Math.max(-Math.PI / 2, Math.min(Math.PI / 2, next.pitch));
    next.zoom = Math.max(0.25, Math.min(8, next.zoom));
    view.current = next;
    setPercent(Math.round(next.zoom * 100));
    renderer.current?.draw(next.yaw, next.pitch, next.zoom, masked.current);
  }
  function orbit(dx: number, dy: number)
  {
    change({ yaw: view.current.yaw - dx, pitch: view.current.pitch + dy });
  }
  function zoom(factor: number) { change({ zoom: view.current.zoom * factor }); }

  useLayoutEffect(() =>
  {
    const node = canvas.current!;
    try { renderer.current = createRenderer(node, mesh); }
    catch (why) { fail(String(why)); return; }
    function resize()
    {
      const ratio = Math.min(window.devicePixelRatio, 2);
      node.width = Math.round(node.clientWidth * ratio);
      node.height = Math.round(node.clientHeight * ratio);
      change({});
    }
    function wheel(event: WheelEvent)
    {
      event.preventDefault();
      zoom(event.deltaY < 0 ? 1.1 : 1 / 1.1);
    }
    function lost() { fail("3D graphics connection lost. Reopen the preview to retry."); }
    const observer = new ResizeObserver(resize);
    observer.observe(node);
    node.addEventListener("wheel", wheel, { passive: false });
    node.addEventListener("webglcontextlost", lost);
    resize();
    if (!hidden) { node.closest("figure")?.scrollIntoView({ block: "nearest" }); }
    return () =>
    {
      observer.disconnect();
      node.removeEventListener("wheel", wheel);
      node.removeEventListener("webglcontextlost", lost);
      renderer.current?.dispose();
      renderer.current = null;
    };
  }, [mesh, fail]);

  // Keep the original bounds, buffers and orbit when hiding a model.
  useLayoutEffect(() =>
  {
    masked.current = hidden;
    change({});
  }, [hidden]);
  const count = mesh.surfaces.reduce((total, surface, i) => total + (hidden?.has(i) ? 0 : surface.triangles.length), 0);
  return <figure className="model-preview">
    <canvas ref={canvas} tabIndex={0} role="img" aria-label={label}
      onPointerDown={event =>
      {
        if (event.button !== 0 || !event.isPrimary) { return; }
        event.currentTarget.setPointerCapture(event.pointerId);
        drag.current = { id: event.pointerId, x: event.clientX, y: event.clientY };
      }}
      onPointerMove={event =>
      {
        const start = drag.current;
        if (start?.id !== event.pointerId) { return; }
        orbit((event.clientX - start.x) / 100, (event.clientY - start.y) / 100);
        start.x = event.clientX;
        start.y = event.clientY;
      }}
      onLostPointerCapture={() => { drag.current = null; }}
      onKeyDown={event =>
      {
        switch (event.key)
        {
          case "ArrowLeft": orbit(-0.15, 0); break;
          case "ArrowRight": orbit(0.15, 0); break;
          case "ArrowUp": orbit(0, -0.15); break;
          case "ArrowDown": orbit(0, 0.15); break;
          case "+": case "=": zoom(1.25); break;
          case "-": zoom(0.8); break;
          case "Home": change(home); break;
          default: return;
        }
        event.preventDefault();
        event.stopPropagation();
      }} />
    <div className="model-controls">
      <button type="button" onClick={() => change({ yaw: 0, pitch: Math.PI / 2 })}>Top</button>
      <button type="button" onClick={() => change({ yaw: 0, pitch: 0 })}>Front</button>
      {hidden && <button type="button" onClick={() => change({ yaw: 0, pitch: -Math.PI / 2 })}>Bottom</button>}
      <button type="button" onClick={() => change(home)}>Reset view</button>
      <button type="button" aria-label="Zoom out" onClick={() => zoom(0.8)}>−</button>
      <span>{percent}%</span>
      <button type="button" aria-label="Zoom in" onClick={() => zoom(1.25)}>+</button>
    </div>
    <figcaption>{count.toLocaleString()} triangles · Drag or use arrows to rotate · Scroll or use +/− to zoom</figcaption>
  </figure>;
}

export function ModelPreview({ footprint, index }: { footprint: number; index: number })
{
  const [mesh, setMesh] = useState<Mesh | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");
  async function toggle()
  {
    setError("");
    if (mesh)
    {
      setMesh(null);
      if (!error) { return; }
    }
    setLoading(true);
    try
    {
      const result = await partsLibrary.previewModel(footprint, index);
      if (!result.surfaces.some(hasVisibleFaces)) { setError("This model is fully transparent."); }
      else { setMesh(result); }
    }
    catch (why) { setError(String(why)); }
    finally { setLoading(false); }
  }
  const open = !!mesh && !error;
  const action = open ? "Close preview" : "Preview 3D model";
  return <>
    <button type="button" aria-label={action + " " + (index + 1)} aria-expanded={open}
      disabled={loading} onClick={() => void toggle()}>{loading ? "Loading…" : action}</button>
    {error && <p role="alert">{error}</p>}
    {open && (mesh.visible
      ? <Viewport mesh={mesh} label={"3D model " + (index + 1)} fail={setError} />
      : <p>Hidden in footprint. <button type="button" onClick={() => setMesh({ ...mesh, visible: true })}>Show hidden model</button></p>)}
  </>;
}
