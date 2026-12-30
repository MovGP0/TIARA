import { memo, useEffect, useLayoutEffect, useRef, useState } from "react";
import { AnnotationDrawing } from "../AnnotationDrawing";
import { schematicTemplates, type CircuitTemplate } from "../bridge";
import { GRID } from "../geometry";
import { Icon } from "../Icon";
import { wireJunctions } from "../Schematic";
import { Dialog } from "../shared/Dialog";
import { PartDrawing } from "../Symbol";
import type { Snapshot } from "../types";
import { VirtualConnections } from "../virtual-connections/VirtualConnections";

type Preview = { sheet: Snapshot } | { error: string };

// Each mounted dock owns its queue. Drop rows leaving the viewport and bound
// in-flight IPC requests, including obsolete ones that cannot be cancelled.
export function createPreviewQueue() {
  const pending = new Set<() => Promise<void>>();
  let running = 0;
  function pump() {
    while (running < 2 && pending.size) {
      const task = pending.values().next().value!;
      pending.delete(task);
      running++;
      void task().finally(() => { running--; pump(); });
    }
  }
  return (id: string, receive: (result: Preview) => void) => {
    let active = true;
    async function load() {
      try {
        const { document } = await schematicTemplates({ type: "preview", id });
        if (!document?.parts.length) { throw new Error("The template has no drawing."); }
        if (active) { receive({ sheet: document }); }
      } catch (why) { if (active) { receive({ error: String(why) }); } }
    }
    pending.add(load);
    pump();
    return () => { active = false; pending.delete(load); };
  };
}

const Drawing = memo(function Drawing({ sheet, name }: { sheet: Snapshot; name: string }) {
  const drawing = useRef<SVGGElement>(null);
  const symbols = new Map(sheet.symbols.map(symbol => [symbol.id, symbol]));
  const equations = new Map(sheet.formattedNotes?.map(note => [note.id, note.content]));
  useLayoutEffect(() => {
    // Measure the actual artwork including rotated devices and offset labels.
    // Native lettering and equations can finish laying out after the first frame.
    const node = drawing.current!;
    const fit = () => {
      const { x, y, width, height } = node.getBBox();
      const box = [x - GRID, y - GRID, width + 2 * GRID, height + 2 * GRID].join(" ");
      const svg = node.ownerSVGElement;
      if (svg && svg.getAttribute("viewBox") !== box) { svg.setAttribute("viewBox", box); }
    };
    fit();
    let frame = 0;
    const observer = new ResizeObserver(() => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(fit);
    });
    observer.observe(node);
    return () => { observer.disconnect(); cancelAnimationFrame(frame); };
  }, []);
  return <svg className="template-drawing" role="img" aria-label={"Preview of " + name}>
    <g ref={drawing}>
      {sheet.wires.map(wire => <line key={wire.id} data-template-wire={wire.id}
        className={wire.kind === "Bus" ? "wire bus" : "wire"}
        x1={wire.from.x * GRID} y1={wire.from.y * GRID} x2={wire.to.x * GRID} y2={wire.to.y * GRID} />)}
      {wireJunctions(sheet.wires).map(({ x, y }) => <circle key={x + ":" + y} className="wire-junction"
        cx={x * GRID} cy={y * GRID} r={2.75} />)}
      {sheet.netNames?.filter(net => net.visible).map(net =>
        <text key={net.wire ?? net.name} className="net-name" data-wire-label-for={net.wire}
          x={net.at.x * GRID} y={net.at.y * GRID} dy={net.wire == null ? undefined : -3}>{net.name}</text>)}
      {sheet.parts.map(part => <PartDrawing key={part.id} part={part} symbol={symbols.get(part.id)}
        selected={false} native={sheet.format === "tsc"} print />)}
      {[...sheet.notes, ...sheet.shapes].map(item => <AnnotationDrawing key={item.id} item={item}
        selected={false} equation={equations.get(item.id)} />)}
      <VirtualConnections sheet={{ ...sheet, selected: [] }} />
    </g>
  </svg>;
});

export function TemplatePreview({ item, queue, edit, busy, canEdit }: {
  item: CircuitTemplate; queue: ReturnType<typeof createPreviewQueue>; edit: () => void; busy: boolean; canEdit: boolean;
}) {
  const frame = useRef<HTMLDivElement>(null);
  const [visible, setVisible] = useState(false);
  const [preview, setPreview] = useState<Preview>();
  const [expanded, expand] = useState(false);
  const [attempt, retry] = useState(0);
  useEffect(() => {
    const observer = new IntersectionObserver(([entry]) => setVisible(entry.isIntersecting));
    observer.observe(frame.current!);
    return () => observer.disconnect();
  }, []);
  const needed = visible || expanded;
  useEffect(() => {
    setPreview(undefined);
    if (!needed) { return; }
    return queue(item.id, setPreview);
  }, [item.id, needed, queue, attempt]);
  return <div ref={frame} className="template-thumbnail">
    {!preview ? <span>{needed && "Loading preview…"}</span> : "error" in preview ?
      <div className="template-unavailable"><span title={preview.error}>Preview unavailable</span>
        <button type="button" onClick={() => retry(n => n + 1)}>Retry preview</button></div>
      : <>
        <Drawing sheet={preview.sheet} name={item.name} />
        <button type="button" className="template-expand" aria-label={"Enlarge preview of " + item.name}
          title="Enlarge preview" onClick={() => expand(true)}><Icon name="search" /></button>
        {expanded && <Dialog title={item.name} className="template-inspect" error="" busy={busy} showHelp={false}
          helpAvailable={false} submitLabel="Edit" submitDisabled={!canEdit} cancelLabel="Close" onCancel={() => expand(false)}
          onSubmit={() => { expand(false); edit(); }}>
          <Drawing sheet={preview.sheet} name={item.name} />
        </Dialog>}
      </>}
  </div>;
}
