import { useEffect, useMemo, useRef, useState } from "react";
import { FootprintEditorSession } from "../wasm.ts";
import { partsLibrary } from "../bridge";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import { FootprintFields } from "./FootprintFields";
import { FootprintPreview, type Geometry } from "./FootprintPreview";
import { ModelAlignment } from "./ModelAlignment";
import { resize, type Distance } from "./ModelUnits";
import { find, parse, put, quote } from "./footprintRecord";
import { canAdd, caption, removable, template, titles } from "./footprintItems";
import type { Footprint, FootprintChange, FootprintDraft, FootprintRecord, Point } from "./types";
import "./footprint-editor.css";

type Props = {
  id: number; footprint: Footprint; geometry?: Geometry | null;
  onCancel: () => void; onApply: (id: number) => void;
};
type Attachment = NonNullable<Awaited<ReturnType<typeof partsLibrary.chooseFootprintModel>>>;
type PreviewQuery = { revision: number; changes: FootprintChange[]; origin?: Point; attachments?: number[]; error: string | null };
type PreviewResponse = { request: PreviewQuery; draft?: FootprintDraft; error?: string };
type EditorResponse = {
  version: number; request: PreviewQuery; available: FootprintRecord[]; release: number[]; close: boolean;
  layout: { board: boolean; current: (FootprintRecord & { caption: string }) | null; summary: string };
  model: { path: string; position: number; unit: Distance; bytes: number | null; sourceMm: number | null } | null;
  confirm: "Discard" | "Remove" | null;
};
type EditorCommand =
  | { type: "SelectCommand"; index: number } | { type: "ModeCommand"; source: boolean }
  | { type: "QueryCommand"; query: string } | { type: "TagCommand" | "AddCommand"; tag: string }
  | { type: "SourceCommand"; text: string } | { type: "AxisCommand"; axis: number; value: string }
  | { type: "AttachCommand" | "RemoveCommand" | "RevertCommand" | "ResetCommand" };
type HostEvent =
  | { type: "EditEvent" | "AddedEvent"; record: ReturnType<typeof describe>; raw?: boolean; sourceMm?: number; file?: Attachment }
  | { type: "MoveEvent"; point: Point } | { type: "UnitEvent"; unit: Distance }
  | { type: "CancelEvent" | "ConfirmEvent" | "DismissEvent" };

const zero: Point = [0,0];

function describe({ index, tag, text }: FootprintRecord)
{
  const record = { index, tag, text };
  return { ...record, caption: caption(record), removable: removable(record),
    path: tag === "model" ? find(parse(text), [1])?.value ?? "" : undefined };
}

export function FootprintEditor(props: Props)
{
  return <Editor key={props.id} {...props} />;
}

function Editor({ id, footprint, geometry, onCancel, onApply }: Props)
{
  const session = useRef<FootprintEditorSession | undefined>(undefined);
  const [view, setView] = useState<EditorResponse>();
  const [result, setResult] = useState<PreviewResponse>();
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);
  const host = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let active = true;
    void partsLibrary.footprintDefinition(id).then(definition => {
      if (!active) { return; }
      session.current = new FootprintEditorSession(JSON.stringify({
        ...definition, records: definition.records.map(describe),
      }));
      setView(JSON.parse(session.current.dispatch("null")));
    }).catch(why => { if (active) { setError(String(why)); } });
    return () => {
      active = false;
      if (!session.current) { return; }
      const tokens: number[] = JSON.parse(session.current.tokens());
      session.current.free();
      session.current = undefined;
      if (tokens.length) { void partsLibrary.releaseFootprintModels(tokens).catch(() => {}); }
    };
  }, [id]);

  useEffect(() => {
    const root = host.current;
    if (!root) { return; }
    const observer = new MutationObserver(() => {
      const search = root.querySelector<HTMLInputElement>("input[type=search]");
      if (!search) { return; }
      observer.disconnect();
      if (document.activeElement === root.closest("dialog")?.querySelector("header button")) { search.focus(); }
    });
    observer.observe(root, { subtree: true, childList: true });
    return () => observer.disconnect();
  }, []);

  // Selection, filtering and unit changes keep the same native preview request.
  const request = useMemo(() => view?.request, [view?.version]);
  const dirty = !!view?.layout.summary;
  useEffect(() => {
    if (!request || !dirty || request.error) { return; }
    let active = true;
    const timer = setTimeout(() => {
      void partsLibrary.previewFootprint(id, request.revision, request.changes, request.origin, request.attachments)
        .then(draft => { if (active) { setResult({ request, draft }); } })
        .catch(why => { if (active) { setResult({ request, error: String(why) }); } });
    }, 250);
    return () => { active = false; clearTimeout(timer); };
  }, [id, request, dirty]);
  const preview = result?.request === request ? result : undefined;
  const draft = preview?.draft;
  const problem = request?.error || preview?.error;
  const current = view?.layout.current;
  const model = view?.model;

  function dispatch(event: EditorCommand | HostEvent)
  {
    if (!session.current) { return; }
    const next: EditorResponse = JSON.parse(session.current.dispatch(JSON.stringify(event)));
    if (next.close) { onCancel(); return; }
    if (next.version !== view?.version) { setError(""); }
    if (next.release.length) { void partsLibrary.releaseFootprintModels(next.release).catch(why => setError(String(why))); }
    setView(next);
  }
  function edit(text: string, raw = false, sourceMm?: number, file?: Attachment)
  {
    if (current) { dispatch({ type: "EditEvent", record: describe({ ...current, text }), raw, sourceMm, file }); }
  }
  function add(tag: string, file?: Attachment)
  {
    if (!view) { return; }
    const source = template(tag, view.available);
    const text = file ? put(source, [1], quote(file.path)) : source;
    dispatch({ type: "AddedEvent", record: describe({ index: 0, tag, text }), file });
  }
  async function attach(replace = false)
  {
    if (!request || saving || view?.layout.board) { return; }
    setSaving(true); setError("");
    try {
      const file = await partsLibrary.chooseFootprintModel(id, request.revision);
      if (!file) { return; }
      if (!session.current) { await partsLibrary.releaseFootprintModels([file.token]); return; }
      if (replace && current) { edit(put(current.text, [1], quote(file.path)), false, undefined, file); }
      else { add("model", file); }
    }
    catch (why) { setError(String(why)); }
    finally { setSaving(false); }
  }
  function send(command: EditorCommand)
  {
    switch (command.type) {
      case "SourceCommand": edit(command.text, true); break;
      case "AddCommand": add(command.tag); break;
      case "AttachCommand": void attach(); break;
      default: dispatch(command);
    }
  }
  async function apply()
  {
    if (!request || !draft || saving) { return; }
    setSaving(true); setError("");
    try { onApply(await partsLibrary.applyFootprint(id, request.revision, request.changes, request.origin, request.attachments)); }
    catch (why) { setError(String(why)); setSaving(false); }
  }

  const discard = view?.confirm === "Discard";
  return <>
    <Dialog title="Edit footprint" className="footprint-editor" busy={saving} error={error || problem || ""}
      helpAvailable={false} showHelp={false} submitDisabled={!draft} submitLabel="Apply changes"
      onSubmit={() => void apply()} onCancel={() => view ? dispatch({ type: "CancelEvent" }) : onCancel()}
      onKeyDown={e => { if (e.key === "Enter" && e.target instanceof HTMLInputElement) { e.preventDefault(); } }}>
      <div ref={host} style={{ display: "contents" }}>
        {view && request ? <Rsx view="FootprintEditorView" send={send} snapshot={{
          layout: view.layout, layer: footprint.layer, model: !!model, preview: problem ? "Error" : draft ? "Ready" : "Waiting",
          tags: Object.entries(titles).filter(([tag]) => canAdd(tag, view.available)),
        }} slots={{
          fields: current && <FootprintFields item={current} board={view.layout.board} change={text => edit(text)}
            model={model ? {
              unit: model.unit, changeUnit: unit => dispatch({ type: "UnitEvent", unit }),
              sourceMm: model.sourceMm ?? undefined, bytes: model.bytes ?? undefined,
              convert: (text, sourceMm) => edit(text, false, sourceMm), replace: () => void attach(true),
            } : undefined} />,
          alignment: current && model?.path && <ModelAlignment key={current.index + ":" + model.path} id={id}
            revision={request.revision} changes={request.changes} origin={request.origin} attachments={request.attachments}
            model={model.position} path={model.path} verified={dirty ? draft?.footprint : footprint} unit={model.unit}
            scaleBy={factor => edit(resize(current.text, factor))} />,
          preview: <FootprintPreview footprint={draft?.footprint ?? footprint} geometry={draft?.geometry ?? geometry}
            origin={view.layout.board ? undefined : {
              point: request.origin ?? zero, base: draft && request.origin ? request.origin : zero,
              move: point => dispatch({ type: "MoveEvent", point }), disabled: saving,
            }} />,
        }} /> : !error && <p>Loading footprint…</p>}
      </div>
    </Dialog>
    {view?.confirm && <Dialog title={discard ? "Discard footprint changes?" : "Remove footprint item?"}
      busy={false} error="" helpAvailable={false} showHelp={false} cancelLabel="Keep editing"
      submitLabel={discard ? "Discard" : "Remove"} onCancel={() => dispatch({ type: "DismissEvent" })}
      onSubmit={() => dispatch({ type: "ConfirmEvent" })}>
      {discard ? "All unapplied changes to this footprint will be lost." :
        "Remove " + (current?.caption ?? "this item") + " from the footprint?"}
    </Dialog>}
  </>;
}
