import { useMemo, useState } from "react";
import { Rsx } from "../instruments/Rsx";
import { useModal, trapFocus } from "../shared/modal";
import { BoardProjection, type Camera } from "./BoardProjection";
import type { Layers } from "./BoardPrintArtwork";
import type { Layout } from "./types";
import { format } from "./rules";
import "./board-viewer.css";

type ProjectionCommand = { camera: Camera; layers: Layers; mask: string; thickness: number; reference: string };

export function BoardViewer({ layout, name, onClose }: { layout: Layout; name: string; onClose: () => void })
{
  const ref = useModal(".pcb-orbit");
  const [projection, update] = useState<ProjectionCommand>();
  const snapshot = useMemo(() => ({
      name, width: layout.width, height: layout.height, size: format(layout.width) + " × " + format(layout.height),
      tracks: layout.tracks.map(track => track.layer ?? "front"),
      parts: layout.parts.map(({ reference, footprint, value, rotation, at, pads }) => ({
        reference, footprint, value, rotation, at, pads: pads.map(({ number, at, net }) => ({ number, at, net })),
      })),
    }), [layout, name]);
  function command(action: "close" | ProjectionCommand)
  {
    if (action === "close") { onClose(); } else { update(action); }
  }
  return <dialog ref={ref} className="workbench-dialog pcb-viewer" aria-label="PCB Viewer" tabIndex={-1}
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
    <Rsx view="BoardViewer" send={command} snapshot={snapshot} slots={{
      projection: projection && <BoardProjection layout={layout} {...projection}
        selected={layout.parts.find(part => part.reference === projection.reference)} />,
    }} />
  </dialog>;
}
