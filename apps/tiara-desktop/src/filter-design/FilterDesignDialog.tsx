import { useEffect, useRef, useState } from "react";
import { checkFilterDesign, exportFilterDtb, exportFilterMacro, openWebsite } from "../bridge";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import { readDtb, StoredDtb } from "./Dtb";
import { Response } from "./Response";
import { SpiceModel } from "./SpiceModel";
import {
  bands, checkSourceSize, download, newFilter, newSpice, readFilter, readSpice, settingsText, specification,
  type FilterDraft, type FilterPreview, type FilterSpec, type SpiceAmplifier,
} from "./settings";
import "./filter-design.css";

type FilterCommand = { type: "change"; value: FilterDraft } | { type: "open" | "save" | "dtb" | "reset" };

interface Props
{
  draft: FilterDraft;
  onChange: (draft: FilterDraft) => void;
  busy: boolean;
  onCreate: (spec: FilterSpec) => Promise<void>;
  onClose: () => void;
}

export function FilterDesignDialog({ draft, onChange, busy, onCreate, onClose }: Props)
{
  const [checked, setChecked] = useState<{ spec: FilterSpec; preview: FilterPreview }>();
  const [pending, setPending] = useState<"check" | "load" | "macro" | "dtb" | null>(null);
  const [error, setError] = useState("");
  const input = useRef<HTMLInputElement>(null);
  const request = useRef(0);
  const revision = useRef(0);
  useEffect(() => () => { request.current++; }, []);

  function apply(settings: FilterDraft)
  {
    request.current++;
    setPending(null);
    setError("");
    setChecked(undefined);
    onChange(settings);
  }

  function replace(settings: FilterDraft)
  {
    revision.current++;
    apply(settings);
  }

  function editSpice(amplifier: SpiceAmplifier<string>)
  {
    // Reject oversized pastes before the syntax highlighter sees them.
    try { checkSourceSize(amplifier.source); }
    catch (reason) { setError(String(reason)); return; }
    apply({ ...draft, amplifier });
  }

  async function check()
  {
    const id = ++request.current;
    setError("");
    setPending("check");
    setChecked(undefined);
    try
    {
      const spec = specification(draft);
      const preview = await checkFilterDesign(spec);
      if (request.current === id) { setChecked({ spec, preview }); }
    }
    catch (reason) { if (request.current === id) { setError(String(reason)); } }
    finally { if (request.current === id) { setPending(null); } }
  }

  async function build()
  {
    if (!checked || pending) { return; }
    setError("");
    try { await onCreate(checked.spec); }
    catch (reason) { setError(String(reason)); }
  }

  async function load(file: File, spice = false)
  {
    const id = ++request.current;
    setPending("load");
    setError("");
    try
    {
      const settings = spice ? { ...draft, amplifier: await readSpice(file) }
        : /\.dtb$/i.test(file.name) ? await readDtb(file) : await readFilter(file);
      if (request.current === id) { replace(settings); }
    }
    catch (reason) { if (request.current === id) { setError(String(reason)); } }
    finally { if (request.current === id) { setPending(null); } }
  }

  async function exportMacro()
  {
    if (!checked || pending) { return; }
    const id = ++request.current;
    setPending("macro");
    setError("");
    try
    {
      const text = await exportFilterMacro(checked.spec);
      if (request.current === id) { download("filter.tsm", text, "application/json"); }
    }
    catch (reason) { if (request.current === id) { setError(String(reason)); } }
    finally { if (request.current === id) { setPending(null); } }
  }

  async function saveDtb()
  {
    const id = ++request.current;
    setPending("dtb");
    setError("");
    try
    {
      const bytes = await exportFilterDtb(specification(draft), draft.dtb?.original ?? null);
      if (request.current === id) { download("filter.dtb", new Uint8Array(bytes), "application/octet-stream"); }
    }
    catch (reason) { if (request.current === id) { setError(String(reason)); } }
    finally { if (request.current === id) { setPending(null); } }
  }

  function save()
  {
    setError("");
    try
    {
      download("filter.json", settingsText(draft), "application/json");
    }
    catch (reason) { setError(String(reason)); }
  }

  function send(command: FilterCommand)
  {
    switch (command.type)
    {
      case "change": apply({ ...command.value, dtb: draft.dtb }); break;
      case "open": input.current?.click(); break;
      case "save": save(); break;
      case "dtb": void saveDtb(); break;
      case "reset": replace(newFilter()); break;
    }
  }

  const { dtb, ...settings } = draft;
  const { amplifier } = settings;
  return <Dialog title="Filter Design" className="filter-design" busy={busy} initialFocus="select" error={error}
    helpAvailable onHelp={() => void openWebsite("filterDesign").catch(reason => setError(String(reason)))}
    onKeyDown={event => {
      if (event.key === "Enter" && event.target instanceof HTMLInputElement && !event.nativeEvent.isComposing)
      {
        event.preventDefault();
        if (!pending && !busy) { void check(); }
      }
    }}
    onCancel={onClose} onSubmit={() => void build()} submitLabel="Build" submitDisabled={!checked || !!pending}
    actions={<button type="button" disabled={busy || !!pending} onClick={() => void check()}>
      {pending === "check" ? "Checking…" : "Check"}
    </button>}>
    <input hidden ref={input} type="file" accept=".json,.dtb,application/json" aria-label="Filter settings file"
      onChange={event => {
        const file = event.target.files?.[0];
        event.target.value = "";
        if (file) { void load(file); }
      }} />
    <Rsx view="FilterDesignDialog" snapshot={{
      settings, pending, checked: !!checked, stored: !!dtb, revision: revision.current,
      bands: Object.entries(bands).map(([id, band]) => ({ id, ...band })), custom: newSpice(),
    }} send={send} />
    {checked ? <Response {...checked} onExport={() => void exportMacro()} exporting={pending === "macro"} disabled={!!pending} />
      : amplifier?.type === "spice" ? <SpiceModel model={amplifier} onChange={editSpice}
        onImport={file => void load(file, true)} />
      : dtb ? <StoredDtb filter={dtb.filter} /> : null}
  </Dialog>;
}
