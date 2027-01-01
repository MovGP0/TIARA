import { useEffect, useRef, useState } from "react";
import { partsLibrary } from "../bridge";
import { Dialog } from "../shared/Dialog";
import { FootprintPreview } from "./FootprintPreview";
import { ManualCanvas } from "./ManualCanvas";
import { ManualProperties } from "./ManualProperties";
import { Rsx } from "../instruments/Rsx";
import { ManualFootprintSession } from "../wasm.ts";
import { draw, duplicate, localError, type Item, type ManualSpec, type Tool, type Unit } from "./manualFootprint";
import type { FootprintDraft, Point } from "./types";
import "./manual-footprint.css";

type Props = { onCancel:()=>void; onCreated:(result:{id:number;path:string})=>void };
type Preview = { spec:ManualSpec; draft?:FootprintDraft; error?:string };
type EditorResponse = {
  spec: ManualSpec; selected: number | null; revision: number; undo: boolean; redo: boolean;
  unit: Unit; pitch: string; step: number; tool: Tool; snap: boolean; inspect: boolean; changed: boolean; pads: number;
};
type EditorEvent =
  | { type: "Rename"; name: string }
  | { type: "Units"; unit: Unit }
  | { type: "Grid"; pitch: string }
  | { type: "Snap" | "Inspect"; enabled: boolean }
  | { type: "Choose"; tool: Tool }
  | { type: "Select"; index: number | null }
  | { type: "Origin"; point: Point }
  | { type: "Place"; item: Item; index?: number }
  | { type: "Undo" | "Redo" | "Remove" | "Add" };

function decode(json: string): EditorResponse
{
  // Empty number inputs become null in JSON. The shared canvas expects NaN.
  return JSON.parse(json, (key, value) => value === null && key !== "selected" ? NaN : value);
}

function useDraft(spec?:ManualSpec):Preview|undefined
{
  const [preview,setPreview] = useState<Preview>();
  const error = spec && localError(spec);
  useEffect(()=>{
    if (!spec || error || !spec.items.length) { return; }
    let active = true;
    const timer = setTimeout(()=>{
      void partsLibrary.previewManualFootprint(spec).then(draft=>{
        if (active) { setPreview({spec,draft}); }
      }).catch(why=>{ if (active) { setPreview({spec,error:String(why)}); } });
    },160);
    return ()=>{ active = false; clearTimeout(timer); };
  },[spec,error]);
  if (spec && error) { return {spec,error}; }
  return preview?.spec===spec ? preview:undefined;
}

export function ManualFootprint({onCancel,onCreated}:Props)
{
  const session = useRef<ManualFootprintSession | undefined>(undefined);
  const field = useRef<{ input: Element | null; id: number }>({ input: null, id: 0 });
  const [view, setView] = useState<EditorResponse>();
  const [saving,setSaving] = useState(false);
  const [error,setError] = useState("");
  const [discard,setDiscard] = useState(false);
  const lock = useRef(false);
  useEffect(() => {
    try {
      session.current = new ManualFootprintSession();
      setView(decode(session.current.dispatch("null", undefined)));
    } catch (why) { setError(String(why)); }
    return () => { session.current?.free(); session.current = undefined; };
  }, []);

  const preview = useDraft(view?.spec);
  if (!view) {
    return <Dialog title="New footprint" className="manual-footprint" helpAvailable={false} showHelp={false}
      submitLabel="Save footprint…" submitDisabled busy={false} onSubmit={() => {}} onCancel={onCancel} error={error}>
      <span role="status">Connecting…</span>
    </Dialog>;
  }
  const { spec, unit, tool, snap, step, inspect, changed, pads: padCount, revision } = view;
  const selected = view.selected ?? -1;
  const current = spec.items[selected];

  function send(event: EditorEvent)
  {
    if (!session.current) { return; }
    if (event.type === "Add") {
      if (tool !== "select" && tool !== "origin") { place(draw(tool, spec.origin, spec.origin, spec.items)); }
      return;
    }
    const input = document.activeElement instanceof HTMLInputElement && document.activeElement.type !== "checkbox"
      ? document.activeElement : null;
    if (field.current.input !== input) { field.current = { input, id: field.current.id + 1 }; }
    const next = decode(session.current.dispatch(JSON.stringify(event), input ? field.current.id : undefined));
    if (next.revision === revision) { next.spec = spec; }
    else { setError(""); }
    setView(next);
  }
  function place(item: Item, index?: number) { send({ type: "Place", item, index }); }
  function origin(point: Point) { send({ type: "Origin", point }); }
  function cancel() { if (changed) { setDiscard(true); } else { onCancel(); } }
  async function save()
  {
    if (lock.current || !preview?.draft || !padCount) { return; }
    lock.current = true;
    setSaving(true); setError("");
    try
    {
      const result = await partsLibrary.createManualFootprint(spec);
      if (result) { onCreated(result); }
    }
    catch (why) { setError(String(why)); }
    finally { lock.current = false; setSaving(false); }
  }
  return <>
    <Dialog title="New footprint" className="manual-footprint" helpAvailable={false} showHelp={false}
      submitLabel="Save footprint…" submitDisabled={!preview?.draft || !padCount} busy={saving}
      onCancel={cancel} onSubmit={()=>void save()} error={error || preview?.error || ""}
      onKeyDown={event=>{
        if (event.key==="Escape" && tool!=="select")
        {
          event.preventDefault(); send({ type: "Choose", tool: "select" }); return;
        }
        if (event.target instanceof HTMLInputElement)
        {
          if (event.key==="Enter") { event.preventDefault(); }
          return;
        }
        if (event.ctrlKey && ["z","y"].includes(event.key.toLowerCase()))
        {
          event.preventDefault(); send({ type: event.key.toLowerCase()==="z" && !event.shiftKey ? "Undo" : "Redo" });
        }
        else if (event.key==="Delete" && !inspect) { event.preventDefault(); send({ type: "Remove" }); }
      }}>
      <Rsx view="ManualFootprint" send={send} snapshot={{
        ...view, preview: preview?.draft ? "Ready" : preview?.error ? "Error" : spec.items.length ? "Pending" : "Empty",
      }} slots={{
        canvas: <ManualCanvas spec={spec} selected={selected} unit={unit} tool={tool} snap={snap} step={step}
          select={index => send({ type: "Select", index: index < 0 ? null : index })} place={place} setOrigin={origin} />,
        preview: preview?.draft && <FootprintPreview {...preview.draft} defaultNumbers fitSmdNumbers />,
        properties: <ManualProperties key={selected} unit={unit} origin={spec.origin} setOrigin={origin} item={current}
          update={item => place(item, selected)} remove={() => send({ type: "Remove" })}
          copy={() => place(duplicate(current, spec.items, step * 4))} />,
      }} />
    </Dialog>
    {discard && <Dialog title="Discard new footprint?" busy={false} helpAvailable={false} showHelp={false} error=""
      cancelLabel="Keep drawing" submitLabel="Discard" onCancel={()=>setDiscard(false)} onSubmit={onCancel}>
      This unsaved footprint and its undo history will be lost.
    </Dialog>}
  </>;
}
