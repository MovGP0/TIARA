import { useEffect, useMemo, useRef, useState } from "react";
import { partsLibrary } from "../bridge";
import { Dialog } from "../shared/Dialog";
import { FootprintFields } from "./FootprintFields";
import { FootprintPreview, type Geometry } from "./FootprintPreview";
import { ModelAlignment } from "./ModelAlignment";
import { resize, type Distance } from "./ModelUnits";
import { find, parse, put, quote } from "./footprintRecord";
import { canAdd, caption, removable, template, titles } from "./footprintItems";
import type { Footprint, FootprintChange, FootprintDefinition, FootprintDraft, FootprintRecord, Point } from "./types";
import "./footprint-editor.css";

type Props = {
  id: number; footprint: Footprint; geometry?: Geometry | null;
  onCancel: () => void; onApply: (id: number) => void;
};
type Item = FootprintRecord & { original?: FootprintRecord; removed?: boolean; sourceMm?: number };
type Attachment = NonNullable<Awaited<ReturnType<typeof partsLibrary.chooseFootprintModel>>>;
const modelPath = (text: string) => find(parse(text),[1])?.value ?? "";
type Preview = { changes: FootprintChange[]; origin?: Point; draft?: FootprintDraft; error?: string };
const zero: Point = [0,0];
const changed = (item: Item) => item.removed || item.original?.text !== item.text;

function usePreview(id: number, revision: number | undefined, changes: FootprintChange[], origin?: Point, attachments?: number[])
{
  const [preview, setPreview] = useState<Preview>();
  useEffect(() => {
    if (revision == null || (!changes.length && !origin)) { setPreview(undefined); return; }
    if (origin && !origin.every(n => Number.isFinite(n) && Number.isSafeInteger(Math.round(n*1e6)) && Math.round(n*1e6)/1e6 === n))
    {
      setPreview({ changes, origin, error: "Enter both origin coordinates in mm, with up to six decimal places." });
      return;
    }
    let active = true;
    const timer = setTimeout(() => {
      if (changes.some(change => change.text !== "" && !change.text.trim()))
      {
        setPreview({ changes, origin, error: "Enter a record or use Remove item." });
        return;
      }
      void partsLibrary.previewFootprint(id, revision, changes, origin, attachments).then(draft => {
        if (active) { setPreview({ changes, origin, draft }); }
      }).catch(why => { if (active) { setPreview({ changes, origin, error: String(why) }); } });
    }, 250);
    return () => { active = false; clearTimeout(timer); };
  }, [id, revision, changes, origin, attachments]);
  return preview?.changes === changes && preview.origin === origin ? preview : undefined;
}

export function FootprintEditor({ id, footprint, geometry, onCancel, onApply }: Props)
{
  const [definition, setDefinition] = useState<FootprintDefinition>();
  const [items, setItems] = useState<Item[]>([]);
  const [index, setIndex] = useState<number>();
  const [source, setSource] = useState(false);
  const [query, setQuery] = useState("");
  const [tag, setTag] = useState("fp_line");
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);
  const [origin, setOrigin] = useState<Point>();
  const [unit, setUnit] = useState<Distance>("mm");
  const files = useRef(new Map<string,Attachment>());
  const mounted = useRef(false);
  const [confirm, setConfirm] = useState<"discard" | "remove">();
  const next = useRef(-1);

  useEffect(() => {
    let active = true;
    mounted.current = true;
    void partsLibrary.footprintDefinition(id).then(result => {
      if (!active) { return; }
      setDefinition(result);
      setItems(result.records.map(original => ({ ...original, original })));
      const preferred = result.board ? "at" : "pad";
      setIndex((result.records.find(record => record.tag === preferred) ?? result.records[0])?.index);
    }).catch(why => { if (active) { setError(String(why)); } });
    const staged = files.current;
    return () => {
      active = false;
      mounted.current = false;
      const tokens = [...staged.values()].map(file => file.token);
      staged.clear();
      if (tokens.length) { void partsLibrary.releaseFootprintModels(tokens).catch(() => {}); }
    };
  }, [id]);

  const changes = useMemo(() => items.filter(changed).map(item => ({
    index: item.original?.index ?? null, text: item.removed ? "" : item.text || " ",
  })), [items]);
  const attachments = useMemo(() => {
    const used = new Set<number>();
    for (const item of items)
    {
      if (item.tag !== "model" || item.removed || !changed(item)) { continue; }
      const file = files.current.get(modelPath(item.text));
      if (file) { used.add(file.token); }
    }
    return used.size ? [...used] : undefined;
  },[items]);
  const preview = usePreview(id, definition?.revision, changes, origin, attachments);
  const dirty = !!changes.length || !!origin;
  const available = items.filter(item => !item.removed);
  const current = items.find(item => item.index === index);
  const editingModel = current?.tag === "model" && !current.removed && !definition?.board;
  const path = editingModel ? modelPath(current.text) : "";
  const addTags = Object.keys(titles).filter(key => canAdd(key, available));
  const newTag = addTags.includes(tag) ? tag : "fp_line";

  function moveOrigin(point: Point)
  {
    setOrigin(point.every(n => n === 0) ? undefined : point);
    setError("");
  }

  function select(index?: number)
  {
    setIndex(index); setSource(false);
  }
  // Release discarded picker data promptly. Keep tokens while editing raw
  // text, which can temporarily be incomplete or refer to another record.
  function retire(item: Item)
  {
    if (item.tag !== "model") { return; }
    const path = modelPath(item.text);
    const file = files.current.get(path);
    if (!file || items.some(other => other !== item && !other.removed && other.tag === "model" && modelPath(other.text) === path)) { return; }
    files.current.delete(path);
    void partsLibrary.releaseFootprintModels([file.token]).catch(why => setError(String(why)));
  }
  function update(patch: Partial<Item>)
  {
    setItems(rows => rows.map(row => row.index === index ? { ...row, ...patch } : row));
    setError("");
  }
  function add()
  {
    const index = next.current--;
    setItems([...items, { index, tag: newTag, text: template(newTag, available) }]);
    setQuery(""); select(index); setError("");
  }
  async function attach(replacing?: Item)
  {
    if (!definition || definition.board || saving) { return; }
    setSaving(true); setError("");
    try
    {
      const file = await partsLibrary.chooseFootprintModel(id,definition.revision);
      if (!file) { return; }
      if (!mounted.current) { await partsLibrary.releaseFootprintModels([file.token]); return; }
      files.current.set(file.path,file);
      const text = put(replacing?.text ?? template("model",available),[1],quote(file.path));
      if (replacing) { retire(replacing); update({ text, sourceMm: undefined }); }
      else
      {
        const index = next.current--;
        setItems([...items,{index,tag:"model",text}]);
        setQuery(""); select(index);
      }
    }
    catch (why) { setError(String(why)); }
    finally { setSaving(false); }
  }
  function remove()
  {
    if (current) { retire(current); }
    if (current?.original) { update({ removed: true }); }
    else
    {
      const remaining = items.filter(row => row.index !== index);
      setItems(remaining); select(remaining.at(-1)?.index); setError("");
    }
    setConfirm(undefined);
  }
  async function apply()
  {
    if (!definition || !preview?.draft || saving) { return; }
    setSaving(true); setError("");
    try { onApply(await partsLibrary.applyFootprint(id, definition.revision, changes, origin, attachments)); }
    catch (why) { setError(String(why)); setSaving(false); }
  }

  return <>
    <Dialog title="Edit footprint" className="footprint-editor" busy={saving} error={error || preview?.error || ""}
      helpAvailable={false} showHelp={false} submitDisabled={!preview?.draft} submitLabel="Apply changes"
      onSubmit={() => void apply()} onCancel={() => dirty ? setConfirm("discard") : onCancel()}
      onKeyDown={e => { if (e.key === "Enter" && e.target instanceof HTMLInputElement) { e.preventDefault(); } }}>
      {!definition ? !error && <p>Loading footprint…</p> : <>
        <div className="fe-heading"><strong>{definition.name}</strong>
          <span>{definition.board ? "Board" : "Library"} · {footprint.layer} · mm / °</span>
        </div>
        <div className="fe-grid">
          <div className="fe-index">
            <input type="search" aria-label="Find footprint item" placeholder="Find item…" value={query} onChange={e => setQuery(e.target.value)} />
            <nav aria-label="Footprint items">{items.map(row => {
              const name = caption(row);
              if (!(name + " " + row.tag).toLowerCase().includes(query.trim().toLowerCase())) { return null; }
              return <button type="button" key={row.index} aria-pressed={row.index === index}
                title={name} onClick={() => select(row.index)} className={row.removed ? "fe-removed" : undefined}>
                <span>{name}</span>{changed(row) && <b aria-hidden="true">{row.removed ? "−" : row.original ? "•" : "+"}</b>}
              </button>;
            })}</nav>
            {!definition.board && <button type="button" onClick={() => void attach()}
              title="Embed a STEP, VRML, STL or SketchUp file in this footprint">Attach 3D model…</button>}
            <div className="fe-row"><select aria-label="New item" value={newTag} onChange={e => setTag(e.target.value)}>
              {addTags.map(key => <option value={key} key={key}>{titles[key]}</option>)}
            </select><button type="button" onClick={add}>Add</button></div>
          </div>
          <section className="fe-form">
            {current ? <>
              <div className="fe-row">
                <button type="button" aria-pressed={!source} onClick={() => setSource(false)}>Fields</button>
                <button type="button" aria-pressed={source} onClick={() => setSource(true)}>KiCad source</button>
                <span className="toolbar-spacer"/>
                {current.original && <button type="button" disabled={!changed(current)}
                  onClick={() => {
                    retire(current);
                    update({ removed: false, text: current.original!.text, sourceMm: undefined });
                  }}>Revert item</button>}
              </div>
              <div className="fe-body" key={current.index}>
                <h3>{caption(current)}</h3>
                {current.removed ? <p>This item will be removed. Revert it to keep it.</p> : source ? <>
                  <p>Edit one record. Keep pad numbers, nets and identifiers unchanged.</p>
                  <textarea aria-label="KiCad record" spellCheck={false} value={current.text} onChange={e => update({ text: e.target.value, sourceMm: undefined })} />
                </> : <FootprintFields item={current} board={definition.board}
                  model={editingModel ? {
                    unit, changeUnit:setUnit, sourceMm:current.sourceMm, bytes:files.current.get(path)?.bytes,
                    convert:(text,sourceMm) => update({text,sourceMm}), replace:() => void attach(current),
                  } : undefined}
                  change={text => update({ text, sourceMm:editingModel && path === modelPath(text) ? current.sourceMm : undefined })} />}
                {!current.removed && (!current.original || removable(current.original)) && <button className="fe-remove" type="button"
                  onClick={() => setConfirm("remove")}>Remove item…</button>}
              </div>
            </> : <p>Add an item to start editing.</p>}
          </section>
          <div className={editingModel ? "fe-preview fe-model-active" : "fe-preview"}>
            <div className="fe-heading"><strong>Preview</strong><span role="status">{!dirty ? "Original" :
              !preview ? "Checking changes…" : preview.error ? "Showing original" :
              [changes.length ? changes.length + (changes.length === 1 ? " item changed" : " items changed") : "",
                origin ? "Origin moved" : ""].filter(Boolean).join(" · ")}</span></div>
            {editingModel && path && <ModelAlignment key={current.index + ":" + path}
              id={id} revision={definition.revision} changes={changes} origin={origin} attachments={attachments}
              model={available.filter(item => item.tag === "model").indexOf(current)}
              path={path} verified={dirty ? preview?.draft?.footprint : footprint} unit={unit}
              scaleBy={factor => update({text:resize(current.text,factor)})} />}
            <FootprintPreview footprint={preview?.draft?.footprint ?? footprint} geometry={preview?.draft?.geometry ?? geometry}
              origin={definition.board ? undefined : {
                point: origin?.every(Number.isFinite) ? origin : zero,
                // The native preview is already rebased. Its (0,0) corresponds
                // to the chosen point in the unchanged item coordinate system.
                base: preview?.draft && origin ? origin : zero, move: moveOrigin, disabled: saving,
              }} />
            {!definition.board && <fieldset className="fe-origin">
              <legend>Local origin · mm</legend>
              <div className="fe-row">
                {["X","Y"].map((axis,i) => <label key={axis}>Origin {axis}
                  <input type="number" step="any" inputMode="decimal" value={origin ? Number.isFinite(origin[i]) ? origin[i] : "" : 0}
                    onChange={event => {
                      const next: Point = [...(origin ?? zero)];
                      next[i] = event.currentTarget.valueAsNumber;
                      moveOrigin(next);
                    }} />
                </label>)}
                <button type="button" disabled={!origin} onClick={() => moveOrigin(zero)}>Reset origin</button>
              </div>
              <p>Drag the crosshair or enter its position. All fields use the original coordinates until you apply the changes.</p>
            </fieldset>}
            {definition.board && <p>Unlock a locked footprint before moving it. Tracks are not rerouted. Review connections in KiCad.</p>}
            <p>Changes stay in this session. Use {definition.board ? "Export board" : "Export footprint"} in the Library manager to save a copy.</p>
          </div>
        </div>
      </>}
    </Dialog>
    {confirm && <Dialog title={confirm === "discard" ? "Discard footprint changes?" : "Remove footprint item?"}
      busy={false} error="" helpAvailable={false} showHelp={false} cancelLabel="Keep editing"
      submitLabel={confirm === "discard" ? "Discard" : "Remove"} onCancel={() => setConfirm(undefined)}
      onSubmit={confirm === "discard" ? onCancel : remove}>
      {confirm === "discard" ? "All unapplied changes to this footprint will be lost." :
        "Remove " + (current ? caption(current) : "this item") + " from the footprint?"}
    </Dialog>}
  </>;
}
