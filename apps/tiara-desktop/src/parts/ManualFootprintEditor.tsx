import { useEffect, useRef, useState } from "react";
import { partsLibrary } from "../bridge";
import { Dialog } from "../shared/Dialog";
import { FootprintPreview } from "./FootprintPreview";
import { ManualCanvas } from "./ManualCanvas";
import { ManualProperties } from "./ManualProperties";
import { draw, duplicate, factor, localError, mm, tools, type Item, type ManualSpec, type Tool, type Unit } from "./manualFootprint";
import type { FootprintDraft, Point } from "./types";
import "./manual-footprint.css";

type Props = { onCancel:()=>void; onCreated:(result:{id:number;path:string})=>void };
type Preview = { spec:ManualSpec; draft?:FootprintDraft; error?:string };
type Entry = {spec:ManualSpec; selected:number};
const blank:ManualSpec = {name:"New_Footprint",origin:[0,0],items:[]};

function useDraft(spec:ManualSpec):Preview|undefined
{
  const [preview,setPreview] = useState<Preview>();
  const error = localError(spec);
  useEffect(()=>{
    if (error || !spec.items.length) { return; }
    let active = true;
    const timer = setTimeout(()=>{
      void partsLibrary.previewManualFootprint(spec).then(draft=>{
        if (active) { setPreview({spec,draft}); }
      }).catch(why=>{ if (active) { setPreview({spec,error:String(why)}); } });
    },160);
    return ()=>{ active = false; clearTimeout(timer); };
  },[spec,error]);
  if (error) { return {spec,error}; }
  return preview?.spec===spec ? preview:undefined;
}

export function ManualFootprint({onCancel,onCreated}:Props)
{
  const [entry,setEntry] = useState<Entry>({spec:blank,selected:-1});
  const undo = useRef<Entry[]>([]), redo = useRef<Entry[]>([]);
  const field = useRef<Element|null>(null);
  const [unit,setUnit] = useState<Unit>("mm");
  const [pitch,setPitch] = useState(0.5);
  const [snap,setSnap] = useState(true);
  const [tool,setTool] = useState<Tool>("select");
  const [inspect,setInspect] = useState(false);
  const [saving,setSaving] = useState(false);
  const [error,setError] = useState("");
  const [discard,setDiscard] = useState(false);
  const lock = useRef(false);
  const {spec,selected} = entry;
  const preview = useDraft(spec);
  const padCount = spec.items.filter(item=>item.kind==="pad").length;
  const current = spec.items[selected];
  const step = mm(pitch*factor(unit));
  const pending = !!spec.items.length && !preview;
  const changed = spec.items.length>0 || spec.name!==blank.name || spec.origin.some(n=>n!==0);

  function commit(spec:ManualSpec,selected:number)
  {
    // Record one history entry per focused numeric/text field, not per key.
    const input = document.activeElement instanceof HTMLInputElement && document.activeElement.type!=="checkbox" ? document.activeElement:null;
    if (!input || input!==field.current)
    {
      undo.current.push(entry);
      if (undo.current.length>100) { undo.current.shift(); }
    }
    field.current = input;
    redo.current = [];
    setEntry({spec,selected});
    setError("");
  }
  function travel(previous:boolean)
  {
    const next = (previous ? undo : redo).current.pop();
    if (!next) { return; }
    (previous ? redo : undo).current.push(entry);
    field.current = null;
    setEntry(next);
    setError("");
    setTool("select");
  }
  function select(index:number) { setEntry({...entry,selected:index}); setTool("select"); }
  function origin(point:Point) { commit({...spec,origin:point},-1); setTool("select"); }
  function place(item:Item,index=spec.items.length)
  {
    const items = [...spec.items];
    items[index] = item;
    commit({...spec,items},index);
    setTool("select");
  }
  function remove()
  {
    if (!current) { return; }
    const items = spec.items.filter((_,i)=>i!==selected);
    commit({...spec,items},Math.min(items.length-1,selected));
    setTool("select");
  }
  function cancel()
  {
    if (changed) { setDiscard(true); }
    else { onCancel(); }
  }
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
          event.preventDefault(); setTool("select"); return;
        }
        if (event.target instanceof HTMLInputElement)
        {
          if (event.key==="Enter") { event.preventDefault(); }
          return;
        }
        if (event.ctrlKey && ["z","y"].includes(event.key.toLowerCase()))
        {
          event.preventDefault(); travel(event.key.toLowerCase()==="z" && !event.shiftKey);
        }
        else if (event.key==="Delete" && !inspect) { event.preventDefault(); remove(); }
      }}>
      <div className="mf-strip mf-top">
        <label>Footprint name<input maxLength={128} value={spec.name} autoComplete="off" spellCheck={false}
          onChange={event=>commit({...spec,name:event.target.value},selected)}/></label>
        <label>Units<select aria-label="Units" value={unit} onChange={event=>{
          const unit = event.target.value as Unit;
          setUnit(unit); setPitch(unit==="mm" ? 0.5:10);
        }}><option value="mm">mm</option><option value="mil">mil</option></select></label>
        <label>Grid<select aria-label="Grid" value={pitch} onChange={event=>setPitch(Number(event.target.value))}>
          {(unit==="mm" ? [0.01,0.05,0.1,0.25,0.5,1,1.27,2.54] : [1,5,10,20,25,50,100])
            .map(n=><option key={n}>{n}</option>)}
        </select></label>
        <label className="mf-check"><input type="checkbox" checked={snap} onChange={e=>setSnap(e.target.checked)}/>Snap</label>
        <button type="button" disabled={!undo.current.length} onClick={()=>travel(true)}>Undo</button>
        <button type="button" disabled={!redo.current.length} onClick={()=>travel(false)}>Redo</button>
        <button type="button" aria-pressed={!inspect} onClick={()=>setInspect(false)}>Draw</button>
        <button type="button" aria-pressed={inspect} onClick={()=>setInspect(true)}>Preview</button>
      </div>
      <div className="mf-layout">
        <section className="mf-main">
          <div hidden={inspect}>
            <div className="mf-strip mf-tools" role="group" aria-label="Drawing tools">
              {(Object.keys(tools) as Tool[]).map(key=><button type="button" key={key} aria-pressed={tool===key}
                onClick={()=>setTool(key)}>{tools[key]}</button>)}
            </div>
            <ManualCanvas spec={spec} selected={selected} unit={unit} tool={tool} snap={snap} step={step}
              select={select} place={place} setOrigin={origin}/>
          </div>
          {inspect && <section className="mf-generated" aria-label="Generated footprint">
            <h3>KiCad preview · mm</h3>
            {preview?.draft ? <FootprintPreview {...preview.draft} defaultNumbers fitSmdNumbers/>
              : <p>{pending ? "Checking geometry…" : spec.items.length ? "Resolve the current error to preview the footprint." : "Draw a pad to start."}</p>}
          </section>}
          <div className="mf-strip mf-status">
            <strong>{padCount} {padCount===1 ? "pad":"pads"} · {spec.items.length} items</strong>
            <span role="status">{pending ? "Checking…" : preview?.error ? "Check dimensions" : !padCount ? "Add a numbered pad to save" : "Ready to save"}</span>
          </div>
          {!inspect && spec.items.some(i=>i.kind==="pad" && i.innerSize) && <p className="mf-inner-hint">Dashed green outlines show inner copper.</p>}
          <p>Save creates a new .kicad_mod file. Check the generated layers and dimensions in Preview before fabrication.</p>
        </section>
        <aside>
          <label>Selected item<select aria-label="Selected item" value={selected} onChange={event=>select(Number(event.target.value))}>
            <option value="-1">Origin</option>
            {spec.items.map((item,i)=><option value={i} key={i}>{i+1} · {tools[item.kind]} {item.kind==="pad" ? item.number
              : item.kind==="text" ? item.text : item.layers.join(", ")}</option>)}
          </select></label>
          {!inspect && tool!=="select" && tool!=="origin" &&
            <button type="button" className="mf-add" onClick={()=>place(draw(tool,spec.origin,spec.origin,spec.items))}>Add at origin</button>}
          <ManualProperties key={selected} unit={unit} origin={spec.origin} setOrigin={origin} item={current}
            update={item=>place(item,selected)} remove={remove} copy={()=>place(duplicate(current,spec.items,step*4))}/>
        </aside>
      </div>
    </Dialog>
    {discard && <Dialog title="Discard new footprint?" busy={false} helpAvailable={false} showHelp={false} error=""
      cancelLabel="Keep drawing" submitLabel="Discard" onCancel={()=>setDiscard(false)} onSubmit={onCancel}>
      This unsaved footprint and its undo history will be lost.
    </Dialog>}
  </>;
}
