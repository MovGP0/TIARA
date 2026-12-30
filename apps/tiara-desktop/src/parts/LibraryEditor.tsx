import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import { partsLibrary } from "../bridge";
import { EditorSettings, editorFont } from "../python-shell/EditorSettings";
import { ScriptEditor } from "../python-shell/ScriptEditor";
import { Dialog } from "../shared/Dialog";
import { SourceEditor } from "../shared/SourceCode";
import { sourceLanguage, type Language } from "../shared/syntax";
import { readOnlyFormat } from "./symbolSelection";
import type { Field, LibraryChange, LibraryEdit, Page, Row, SavedLibrary, SymbolDefinition } from "./types";
import "./parts.css";

const template = `(symbol "NewComponent"
  (in_bom yes) (on_board yes)
  (property "Reference" "U" (at 0 3.81 0) (effects (font (size 1.27 1.27))))
  (property "Value" "NewComponent" (at 0 -3.81 0) (effects (font (size 1.27 1.27))))
  (symbol "NewComponent_0_1"
    (rectangle (start -2.54 2.54) (end 2.54 -2.54)
      (stroke (width 0.254) (type default)) (fill (type background))))
  (symbol "NewComponent_1_1"
    (pin passive line (at -5.08 0 0) (length 2.54)
      (name "A" (effects (font (size 1.27 1.27))))
      (number "1" (effects (font (size 1.27 1.27)))))
    (pin passive line (at 5.08 0 180) (length 2.54)
      (name "B" (effects (font (size 1.27 1.27))))
      (number "2" (effects (font (size 1.27 1.27)))))))`;

type Props = {
  library: SavedLibrary;
  selected?: Row;
  onCancel: () => void;
  onChange: (result?: LibraryChange) => void;
};
type Confirm = { title: string; message: string; label: string; accept: () => void };
type Mode = "properties" | "source" | "new" | "duplicate" | "rename";

function Symbols({ library, selected, onSelect }: {
  library: SavedLibrary; selected?: Row; onSelect: (row: Row) => void;
})
{
  const [offset, setOffset] = useState(selected ? Math.floor((selected.id-library.revision)/100)*100 : 0);
  const [query, setQuery] = useState("");
  const [page, setPage] = useState<Page>();
  const [error, setError] = useState("");
  const current = useRef<HTMLButtonElement>(null);
  useEffect(() =>
  {
    let active = true;
    setError(""); setPage(undefined);
    const timer = window.setTimeout(() =>
    {
      void partsLibrary.symbols(query, offset, library.name)
        .then(result => { if (active) { setPage(result); } })
        .catch(why => { if (active) { setError(String(why)); } });
    }, query ? 150 : 0);
    return () => { active = false; window.clearTimeout(timer); };
  }, [library.name, query, offset]);
  useEffect(() => { current.current?.scrollIntoView({ block: "nearest" }); }, [page]);
  return <div className="parts-index">
    <input type="search" aria-label="Find library component" placeholder="Find a component…" maxLength={200}
      value={query} onChange={event => { setQuery(event.target.value); setOffset(0); }}
      onKeyDown={event => { if (event.key === "Enter") { event.preventDefault(); } }} />
    <nav aria-label="Library components">
      {error ? <p role="alert">{error}</p> : !page ? <p>Searching…</p> : !page.total ? <p>No matching components.</p> :
        page.rows.map(row => <button key={row.id} type="button" ref={selected?.id === row.id ? current : undefined}
          aria-pressed={selected?.id === row.id} onClick={() => onSelect(row)}>{row.name}</button>)}
    </nav>
    <div className="parts-actions">
      <button type="button" aria-label="Previous library components" disabled={!offset} onClick={() => setOffset(offset-100)}>‹</button>
      <span>{page?.total ? `${offset+1}–${offset+page.rows.length} of ${page.total}` : ""}</span>
      <button type="button" aria-label="Next library components" disabled={!page || offset+100 >= page.total}
        onClick={() => setOffset(offset+100)}>›</button>
    </div>
  </div>;
}

function Properties({ fields, onChange }: { fields: Field[]; onChange: (fields: Field[]) => void })
{
  function update(index: number, patch: Partial<Field>)
  {
    onChange(fields.map((field, i) => i === index ? { ...field, ...patch } : field));
  }
  return <>
    <p>Only properties defined on this component are listed. Use KiCad source to edit the drawing, pins or inheritance.</p>
    <div className="symbol-fields">
      <strong>Property</strong><strong>Value</strong><span />
      {fields.map((field, index) => {
        const language = sourceLanguage(field.name, field.value);
        return <div key={index}>
          <input aria-label={`Property name ${index+1}`} value={field.name} onChange={event => update(index, { name: event.target.value })} />
          <SourceEditor language={language} rows={language ? 6 : 1} aria-label={`Property value ${index+1}`}
            value={field.value} onChange={event => update(index, { value: event.target.value })} />
          <button type="button" aria-label={`Remove property ${index+1}`} onClick={() => onChange(fields.filter((_, i) => i !== index))}>×</button>
        </div>;
      })}
    </div>
    <button type="button" onClick={() => onChange([...fields, { name: "", value: "" }])}>Add property</button>
  </>;
}

export function LibraryEditor({ library, selected, onCancel, onChange }: Props)
{
  const [symbol, setSymbol] = useState(selected);
  const [mode, setMode] = useState<Mode>("properties");
  const [name, setName] = useState(library.name);
  const [definition, setDefinition] = useState<SymbolDefinition>();
  const [fields, setFields] = useState<Field[]>([]);
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");
  const [confirm, setConfirm] = useState<Confirm>();
  const [code, setCode] = useState<{ index: number; language: Language }>();
  const [font, setFont] = useState(editorFont);
  const [settings, setSettings] = useState(false);
  const tabs = useRef<HTMLDivElement>(null);
  const content = useRef<HTMLDivElement>(null);
  const panel = useId();
  const current = code && fields[code.index];
  // Keep the tab open while editing a custom field, even when its declaration is temporarily incomplete.
  const sources = mode === "properties" ? fields.flatMap((field, index) => {
    const language = code?.index === index ? code.language : sourceLanguage(field.name, field.value);
    return language ? [{ index, language, name: field.name.trim() || language.toUpperCase() }] : [];
  }) : [];
  useLayoutEffect(() => {
    if (code) { content.current?.querySelector<HTMLTextAreaElement>(".py-code textarea")?.focus(); }
  }, [code]);
  const format = readOnlyFormat(library);
  const adding = mode === "new" || mode === "duplicate";
  const dirty = mode === "rename" ? name !== library.name : mode === "new" ? text !== template :
    !!definition && (mode === "properties" ? JSON.stringify(fields) !== JSON.stringify(definition.fields) : text !== definition.text);
  const disabled = loading || (mode === "rename" ? !name.trim() || !dirty : mode === "properties"
    ? !dirty || fields.some(field => !field.name.trim()) : !text.trim() || (!dirty && mode !== "new"));

  useEffect(() =>
  {
    setDefinition(undefined); setError(""); setText(""); setFields([]);
    if (!symbol || format) { return; }
    let current = true;
    setLoading(true);
    void partsLibrary.definition(symbol.id).then(result =>
    {
      if (!current) { return; }
      setDefinition(result); setFields(result.fields); setText(result.text);
    }).catch(why => { if (current) { setError(String(why)); } })
      .finally(() => { if (current) { setLoading(false); } });
    return () => { current = false; };
  }, [symbol, format]);

  function leave(accept: () => void)
  {
    if (!dirty) { accept(); return; }
    setConfirm({ title: "Discard changes?", message: "Unsaved edits will be lost.", label: "Discard changes", accept });
  }
  function switchTo(next: Mode, row = symbol)
  {
    if (mode === next && symbol?.id === row?.id) { return; }
    leave(() =>
    {
      setError(""); setMode(next); setSymbol(row); setName(library.name);
      setText(next === "new" ? template : definition?.text ?? "");
      setFields(definition?.fields ?? []);
    });
  }
  async function apply(edit?: LibraryEdit)
  {
    setBusy(true); setError("");
    try
    {
      if (edit)
      {
        const result = await partsLibrary.change(library.name, library.revision, edit);
        onChange(edit.action === "delete" || edit.action === "rename" ? { name: result.name } : result);
      }
      else { await partsLibrary.remove(library.name, library.revision); onChange(); }
    }
    catch (why) { setError(String(why)); }
    finally { setBusy(false); }
  }
  function save()
  {
    if (mode === "rename") { void apply({ action: "rename", name }); }
    else if (adding) { void apply({ action: "add", text }); }
    else if (symbol && definition)
    {
      void apply(mode === "properties"
        ? { action: "replace", id: symbol.id, text: definition.text, fields }
        : { action: "replace", id: symbol.id, text });
    }
  }
  if (format)
  {
    return <Dialog title="Remove symbol library" busy={busy} error={error} showHelp={false} helpAvailable={false}
      submitLabel="Remove library" onCancel={onCancel} onSubmit={() => void apply()}>
      <p>Remove the saved {format} library <strong>{library.name}</strong> from this computer?</p>
      <p>Source files and components already placed in drafts stay unchanged.</p>
    </Dialog>;
  }
  return <>
    <Dialog title="Edit library" className={"parts-library library-editor" + (current ? " library-code" : "")} busy={busy} error={error}
      onKeyDown={event => {
        if (!current || busy || event.nativeEvent.isComposing) { return; }
        if (event.key === "Escape") {
          event.preventDefault();
          setCode(undefined);
          tabs.current?.querySelector("button")?.focus();
        }
        if (!event.ctrlKey && !event.metaKey) { return; }
        if (event.key === ",") { event.preventDefault(); setSettings(true); }
        if (event.key.toLowerCase() === "s" && !event.repeat && !disabled) { save(); }
      }}
      showHelp={false} helpAvailable={false} onCancel={() => leave(onCancel)} onSubmit={save} submitDisabled={disabled}
      submitLabel={mode === "rename" ? "Save name" : adding ? "Add component" : "Save changes"}>
      {sources.length > 0 && <div className="library-tabs">
        <div ref={tabs} role="tablist" aria-label="Component editor" onKeyDown={event => {
          const buttons = [...event.currentTarget.querySelectorAll("button")];
          const from = buttons.indexOf(event.target as HTMLButtonElement);
          const step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
          const to = event.key === "Home" ? 0 : event.key === "End" ? buttons.length - 1 :
            step ? (from + step + buttons.length) % buttons.length : -1;
          if (to < 0 || from < 0) { return; }
          event.preventDefault();
          buttons[to].focus();
        }}>
          <button type="button" role="tab" id={panel + "-fields"} aria-selected={!current} aria-controls={panel}
            tabIndex={current ? -1 : 0} onClick={() => setCode(undefined)}>Component</button>
          {sources.map(source => <button key={source.index} type="button" role="tab" id={panel + "-" + source.index}
            aria-controls={panel} aria-selected={code?.index === source.index} tabIndex={code?.index === source.index ? 0 : -1}
            title={"Edit " + source.name + " in a full-window tab"} onClick={() => setCode(source)}>{source.name}</button>)}
        </div>
        {current && <button type="button" title="Editor settings (Ctrl+,)" onClick={() => setSettings(true)}>Settings</button>}
      </div>}
      <div ref={content} id={panel} role={sources.length ? "tabpanel" : undefined} aria-labelledby={sources.length ? panel + "-" + (code?.index ?? "fields") : undefined}>
      {current && code && <ScriptEditor key={code.index} language={code.language} font={font} busy={busy}
        filename={[library.name, symbol?.name, current.name].join(" / ")} dirty={dirty} value={current.value}
        onChange={value => setFields(fields.map((field, i) => i === code.index ? { ...field, value } : field))} />}
      <div hidden={!!current}>
      <div className="parts-actions">
        <strong>{library.name} · {library.count} {library.count === 1 ? "component" : "components"}</strong>
        <button type="button" disabled={loading} onClick={() => switchTo("new")}>New component</button>
        <button type="button" disabled={loading} onClick={() => switchTo("rename")}>Rename library</button>
        <button type="button" disabled={dirty} onClick={() => setConfirm({
          title: "Remove symbol library", label: "Remove library", accept: () => void apply(),
          message: `Remove all saved symbols and local edits in ${library.name}? Export a copy first to keep edits. Source files and components already placed in drafts stay unchanged.`,
        })}>Remove library…</button>
      </div>
      <p className="parts-hint">{library.edited ? "Locally edited library." : "Changes are saved on this computer."} Export a KiCad copy to keep your edits before removing or reimporting a library.</p>
      <div className="parts-grid">
        <Symbols library={library} selected={adding || mode === "rename" ? undefined : symbol} onSelect={row => switchTo("properties", row)} />
        <section>
          {mode === "rename" ? <label>Library name <input value={name} onChange={event => setName(event.target.value)} /></label>
            : loading ? <p role="status">Loading definition…</p>
            : !adding && !definition ? <p>Select a component to edit its properties or KiCad source, or choose New component.</p>
            : <>
              <h3>{mode === "new" ? "New component" : mode === "duplicate" ? `Duplicate ${symbol?.name}` : symbol?.name}</h3>
              {!adding && symbol && <div className="parts-actions">
                <button type="button" aria-pressed={mode === "properties"} onClick={() => switchTo("properties")}>Properties</button>
                <button type="button" aria-pressed={mode === "source"} onClick={() => switchTo("source")}>KiCad source</button>
                <button type="button" onClick={() => switchTo("duplicate")}>Duplicate</button>
                <button type="button" disabled={dirty || library.count <= 1} title={library.count <= 1 ? "Remove the library to delete its last component." : undefined}
                  onClick={() => setConfirm({ title: "Delete component", label: "Delete component",
                    message: `Delete ${symbol.name} from ${library.name}? Placed components stay unchanged.`,
                    accept: () => void apply({ action: "delete", id: symbol.id }) })}>Delete…</button>
              </div>}
              {mode === "properties" ? <Properties fields={fields} onChange={setFields} /> : <>
                <p>{adding ? "Choose a unique name. Update the outer symbol name, nested unit names and Value property to match."
                  : "Edit one complete KiCad symbol. Renaming a symbol may affect other components that inherit from it."}</p>
                <textarea className="symbol-source" aria-label="KiCad definition" spellCheck={false} value={text}
                  onChange={event => setText(event.target.value)} />
              </>}
            </>}
        </section>
      </div>
      </div>
      </div>
    </Dialog>
    {settings && <EditorSettings font={font} onApply={setFont} onClose={() => setSettings(false)} />}
    {confirm && <Dialog title={confirm.title} busy={false} error="" showHelp={false} helpAvailable={false}
      submitLabel={confirm.label} onCancel={() => setConfirm(undefined)}
      onSubmit={() => { setConfirm(undefined); confirm.accept(); }}><p>{confirm.message}</p></Dialog>}
  </>;
}
