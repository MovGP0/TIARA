import { useEffect, useRef, useState } from "react";
import { partsLibrary } from "../bridge";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import { FootprintPreview } from "./FootprintPreview";
import type { FplOptions, FplRequest } from "./types";
import "./fpl-export.css";

type Props = { id:number; onClose:(path?:string)=>void };
type Options = FplOptions & { revision:number };

type DraftEvent = { destination: Pick<FplRequest, "libraryId" | "group" | "name"> | null; issue: string };

export function FplExport({id,onClose}:Props)
{
  const [options,setOptions] = useState<Options>();
  const [draft,setDraft] = useState<DraftEvent>();
  const [error,setError] = useState("");
  const [saving,setSaving] = useState(false);
  const [attempt,setAttempt] = useState(0);
  const lock = useRef(false);

  useEffect(()=>{
    let active = true;
    async function check()
    {
      const {revision,board} = await partsLibrary.footprintDefinition(id);
      if (!active) { return; }
      if (board) { throw new Error("Select a standalone library footprint."); }
      const result = await partsLibrary.fplOptions(id,revision);
      if (active) { setOptions({...result,revision}); }
    }
    void check().catch(why=>{ if (active) { setError(String(why)); } });
    return ()=>{ active = false; };
  },[id,attempt]);

  async function save()
  {
    if (lock.current || !options || !draft?.destination) { return; }
    lock.current = true;
    setError(""); setSaving(true);
    const request:FplRequest = {id,revision:options.revision,...draft.destination,warnings:options.warnings};
    try
    {
      const path = await partsLibrary.exportFpl(request);
      if (path) { onClose(path); }
    }
    catch (why) { setError(String(why)); }
    finally { lock.current = false; setSaving(false); }
  }
  return <Dialog title="Add to TINA library" className="fpl-export" showHelp={false} helpAvailable={false}
    onCancel={()=>onClose()} onSubmit={()=>void save()} busy={saving} error={error || draft?.issue || ""}
    submitLabel="Save FPL copy…" submitDisabled={!draft?.destination || !options}
    actions={error && <button type="button" onClick={()=>{
      setError(""); setDraft(undefined); setOptions(undefined); setAttempt(n=>n+1);
    }}>Check again</button>}>
    {!options ? !error && <p role="status">Checking footprint compatibility…</p> :
      <Rsx<DraftEvent> view="FplExport"
        snapshot={{ libraries: options.libraries, warnings: options.warnings, footprint: options.footprint.name, pads: options.footprint.pads.length }}
        send={event => { setError(""); setDraft(event); }}
        slots={{ preview: <FootprintPreview footprint={options.footprint} defaultNumbers fitSmdNumbers/> }} />}
  </Dialog>;
}
