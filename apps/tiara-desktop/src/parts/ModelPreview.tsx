import { useLayoutEffect, useRef, useState } from "react";
import { partsLibrary } from "../bridge";
import { Rsx } from "../instruments/Rsx";
import { createRenderer, hasVisibleFaces } from "./modelRenderer";
import type { Mesh } from "./types";

type CameraCommand = { yaw: number; pitch: number; zoom: number };

export function Viewport({ mesh, label, hidden, fail }: {
  mesh: Mesh; label: string; hidden?: ReadonlySet<number>; fail: (why: string) => void;
})
{
  const host = useRef<HTMLDivElement>(null);
  const [canvas, setCanvas] = useState<HTMLCanvasElement | null>(null);
  const camera = useRef<CameraCommand | null>(null);
  const masked = useRef(hidden);
  const renderer = useRef<ReturnType<typeof createRenderer> | null>(null);

  function draw()
  {
    const view = camera.current;
    if (view) { renderer.current?.draw(view.yaw, view.pitch, view.zoom, masked.current); }
  }
  function change(view: CameraCommand)
  {
    camera.current = view;
    if (!canvas) { setCanvas(host.current?.querySelector("canvas") ?? null); }
    draw();
  }

  useLayoutEffect(() =>
  {
    if (!canvas) { return; }
    const node = canvas;
    try { renderer.current = createRenderer(node, mesh); }
    catch (why) { fail(String(why)); return; }
    function resize()
    {
      const ratio = Math.min(window.devicePixelRatio, 2);
      node.width = Math.round(node.clientWidth * ratio);
      node.height = Math.round(node.clientHeight * ratio);
      draw();
    }
    function lost() { fail("3D graphics connection lost. Reopen the preview to retry."); }
    const observer = new ResizeObserver(resize);
    observer.observe(node);
    node.addEventListener("webglcontextlost", lost);
    resize();
    if (!masked.current) { node.closest("figure")?.scrollIntoView({ block: "nearest" }); }
    return () =>
    {
      observer.disconnect();
      node.removeEventListener("webglcontextlost", lost);
      renderer.current?.dispose();
      renderer.current = null;
    };
  }, [canvas, mesh, fail]);

  useLayoutEffect(() =>
  {
    masked.current = hidden;
    draw();
  }, [hidden]);
  return <div ref={host} style={{ display: "contents" }}>
    <Rsx view="ModelViewport" send={change} snapshot={{
      label, triangles: mesh.surfaces.map(surface => surface.triangles.length), hidden: hidden && [...hidden],
    }} />
  </div>;
}

export function ModelPreview({ footprint, index }: { footprint: number; index: number })
{
  return <Preview key={footprint + ":" + index} footprint={footprint} index={index} />;
}

function Preview({ footprint, index }: { footprint: number; index: number })
{
  const [mesh, setMesh] = useState<Mesh | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");
  async function dispatch(command: "load" | "close")
  {
    setError("");
    setMesh(null);
    if (command === "close") { return; }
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
  return <Rsx view="ModelPreview" snapshot={{ index, visible: mesh?.visible, loading, error }} send={dispatch}
    slots={{ viewport: mesh && <Viewport mesh={mesh} label={"3D model " + (index + 1)} fail={setError} /> }} />;
}
