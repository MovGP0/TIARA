import { useEffect, useRef, useState } from "react";
import { partsLibrary } from "../bridge";
import { Dialog } from "../shared/Dialog";
import { FootprintPreview } from "./FootprintPreview";
import type { FplOptions, FplRequest } from "./types";
import "./fpl-export.css";

type Props = { id:number; onClose:(path?:string)=>void };
type Options = FplOptions & { revision:number };

function nameIssue(value:string)
{
  if (value && value.trim()!==value) { return "Remove leading or trailing spaces."; }
  if (value.length>255 || /\p{Cc}/u.test(value)) { return "Use up to 255 characters without control characters."; }
}

export function FplExport({id,onClose}:Props)
{
  const [options,setOptions] = useState<Options>();
  const [name,setName] = useState("");
  const [libraryId,setLibraryId] = useState<number|null>(null);
  const [groupIndex,setGroupIndex] = useState(-1);
  const [newGroup,setNewGroup] = useState("");
  const [accepted,setAccepted] = useState(false);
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

  const library = options?.libraries.find(l=>l.id===libraryId);
  const group = groupIndex===-1 ? newGroup : library?.groups[groupIndex];
  const issue = (libraryId===null && nameIssue(name)) || (groupIndex===-1 && nameIssue(newGroup));
  const disabled = !options || !group || !!issue || (libraryId===null ? !name : !library)
    || (options.warnings.length>0 && !accepted);
  function choose(value:string)
  {
    const target = value==="" ? null : Number(value);
    const groups = options?.libraries.find(l=>l.id===target)?.groups;
    setLibraryId(target);
    setGroupIndex(groups?.length ? 0:-1);
    setAccepted(false);
    setError("");
  }
  async function save()
  {
    if (disabled || lock.current || !options || !group) { return; }
    lock.current = true;
    setError(""); setSaving(true);
    const request:FplRequest = {id,revision:options.revision,libraryId,name:libraryId===null ? name:"",
      group,warnings:options.warnings};
    try
    {
      const path = await partsLibrary.exportFpl(request);
      if (path) { onClose(path); }
    }
    catch (why) { setError(String(why)); }
    finally { lock.current = false; setSaving(false); }
  }
  return <Dialog title="Add to TINA library" className="fpl-export" showHelp={false} helpAvailable={false}
    onCancel={()=>onClose()} onSubmit={()=>void save()} busy={saving} error={error || issue || ""}
    submitLabel="Save FPL copy…" submitDisabled={disabled}
    actions={error && <button type="button" onClick={()=>{
      choose(""); setOptions(undefined); setAttempt(n=>n+1);
    }}>Check again</button>}>
    {!options ? !error && <p role="status">Checking footprint compatibility…</p> : <div className="fpl-layout">
      <div className="fpl-target">
        <h3>Destination</h3>
        <label>TINA footprint library
          <select aria-label="TINA footprint library" value={libraryId??""} onChange={event=>choose(event.target.value)}>
            <option value="">New library</option>
            {options.libraries.map(l=><option key={l.id} value={l.id}>{l.label}</option>)}
          </select>
        </label>
        {libraryId===null && <label>Library name
          <input autoComplete="off" maxLength={255} value={name} onChange={event=>{ setName(event.target.value); setError(""); }}/>
        </label>}
        {library && !!library.groups.length && <label>Group
          <select aria-label="Group" value={groupIndex} onChange={event=>{
            setGroupIndex(Number(event.target.value)); setError("");
          }}>
            {library.groups.map((g,i)=><option key={i} value={i}>{g}</option>)}
            <option value={-1}>New group…</option>
          </select>
        </label>}
        {groupIndex===-1 && <label>New group name
          <input autoComplete="off" maxLength={255} value={newGroup} onChange={event=>{ setNewGroup(event.target.value); setError(""); }}/>
        </label>}
        <p>Save a new .fpl copy. The imported files stay unchanged. Import the saved copy to inspect it here.</p>
        {!options.libraries.length && <p>To extend an existing library, import its .fpl file in the Library manager first.</p>}
        {!!options.warnings.length && <div className="conversion-warnings">
          <strong>Conversion losses</strong>
          <ul>{options.warnings.map((warning,i)=><li key={i}>{warning}</li>)}</ul>
          <label><input type="checkbox" checked={accepted} onChange={event=>setAccepted(event.target.checked)}/>
            I accept the listed losses</label>
        </div>}
      </div>
      <section className="fpl-preview" aria-label="Converted pads">
        <h3>{options.footprint.name}</h3>
        <p>{options.footprint.pads.length} pads · TINA footprint · mm</p>
        <FootprintPreview footprint={options.footprint} defaultNumbers fitSmdNumbers/>
      </section>
    </div>}
  </Dialog>;
}
