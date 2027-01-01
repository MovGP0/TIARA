import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import { partsLibrary } from "../bridge";
import { Rsx } from "../instruments/Rsx";
import { EditorSettings, editorFont } from "../python-shell/EditorSettings";
import { ScriptEditor } from "../python-shell/ScriptEditor";
import { Dialog } from "../shared/Dialog";
import { SourceEditor } from "../shared/SourceCode";
import { sourceLanguage, type Language } from "../shared/syntax";
import { readOnlyFormat } from "./symbolSelection";
import type { LibraryChange, LibraryEdit, Page, Row, SavedLibrary, SymbolDefinition } from "./types";
import { LibraryEditorSession } from "../wasm.ts";
import "./parts.css";

type Props = {
  library: SavedLibrary;
  selected?: Row;
  onCancel: () => void;
  onChange: (result?: LibraryChange) => void;
};
type HostCommand = { type: "Close" | "ResetError" | "Settings" | "Remove" } | { type: "Apply"; edit: LibraryEdit };
type EditorResponse = {
  draft: {
    symbol: Row | null; query: string; offset: number; definition: SymbolDefinition;
    code: { index: number; language: Language } | null;
  };
  dirty: boolean; disabled: boolean; label: string;
  confirm: { title: string; label: string; message: string } | null;
  command: HostCommand | null;
};
type EditorEvent =
  | { type: "Save" | "Cancel" | "Dismiss" | "Confirm" | "Settings" | "Remove" | "Delete" | "AddField" }
  | { type: "Search"; query: string }
  | { type: "Page"; offset: number }
  | { type: "Select"; row: Pick<Row, "id" | "name"> }
  | { type: "Switch"; mode: "New" | "Duplicate" | "Rename" | "Source" | "Properties" }
  | { type: "Rename"; name: string }
  | { type: "Text"; text: string }
  | { type: "FieldName"; index: number; name: string }
  | { type: "FieldValue"; index: number; value: string }
  | { type: "RemoveField"; index: number }
  | { type: "Tab"; code: EditorResponse["draft"]["code"] }
  | { type: "Loaded"; id: number; definition: SymbolDefinition }
  | { type: "Failed"; id: number };

export function LibraryEditor(props: Props)
{
  const { library, selected } = props;
  return <EditorSession key={JSON.stringify([library.name, library.revision, selected?.id])} {...props} />;
}

function EditorSession({ library, selected, onCancel, onChange }: Props)
{
  const format = readOnlyFormat(library);
  const panel = useId();
  const session = useRef<LibraryEditorSession | undefined>(undefined);
  const [view, setView] = useState<EditorResponse>();
  const [page, setPage] = useState<Page>();
  const [searchError, setSearchError] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [font, setFont] = useState(editorFont);
  const [settings, setSettings] = useState(false);
  const { symbol, query, offset, code, definition } = view?.draft ?? {};
  const fields = definition?.fields ?? [];
  const languages = fields.map(field => sourceLanguage(field.name, field.value));
  const confirm = view?.confirm;

  useEffect(() => {
    if (format) { return; }
    try {
      session.current = new LibraryEditorSession(JSON.stringify({ library, selected }));
      setView(JSON.parse(session.current.dispatch("null")));
    } catch (why) { setError(String(why)); }
    return () => { session.current?.free(); session.current = undefined; };
  }, []);

  function send(event: EditorEvent)
  {
    if (!session.current) { return; }
    const result: EditorResponse = JSON.parse(session.current.dispatch(JSON.stringify(event)));
    setView(result);
    const command = result.command;
    switch (command?.type) {
      case "Close": onCancel(); break;
      case "ResetError": setError(""); break;
      case "Settings": setSettings(true); break;
      case "Remove": void apply(); break;
      case "Apply": void apply(command.edit); break;
    }
  }

  useEffect(() => {
    if (query === undefined || offset === undefined) { return; }
    let active = true;
    setSearchError(""); setPage(undefined);
    const timer = window.setTimeout(() => {
      void partsLibrary.symbols(query, offset, library.name)
        .then(result => { if (active) { setPage(result); } })
        .catch(why => { if (active) { setSearchError(String(why)); } });
    }, query ? 150 : 0);
    return () => { active = false; window.clearTimeout(timer); };
  }, [library.name, query, offset]);

  useEffect(() => {
    const id = symbol?.id;
    if (id === undefined) { return; }
    let active = true;
    void partsLibrary.definition(id).then(result => {
      if (active) { send({ type: "Loaded", id, definition: result }); }
    }).catch(why => {
      if (active) { send({ type: "Failed", id }); setError(String(why)); }
    });
    return () => { active = false; };
  }, [symbol?.id]);

  // Both the Dioxus mount and React portals may appear after the dialog opens.
  const root = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const host = root.current!;
    if (!host) { return; }
    const observer = new MutationObserver(sync);
    function sync() {
      const area = host.querySelector<HTMLTextAreaElement>(".py-code textarea");
      const search = host.querySelector<HTMLInputElement>("input[type=search]");
      if (code && area) { area.focus(); observer.disconnect(); }
      else if (!code && search) {
        if (document.activeElement === host.closest("dialog")?.querySelector("header button")) { search.focus(); }
        observer.disconnect();
      }
    }
    observer.observe(host, { subtree: true, childList: true });
    sync();
  }, [code?.index]);
  useEffect(() => {
    if (!page || !root.current) { return; }
    const host = root.current;
    const frame = requestAnimationFrame(() => host.querySelector('nav [aria-pressed=true]')?.scrollIntoView({ block: "nearest" }));
    return () => cancelAnimationFrame(frame);
  }, [page]);

  async function apply(edit?: LibraryEdit)
  {
    setBusy(true); setError("");
    try {
      if (edit) {
        const result = await partsLibrary.change(library.name, library.revision, edit);
        onChange(edit.action === "delete" || edit.action === "rename" ? { name: result.name } : result);
      }
      else { await partsLibrary.remove(library.name, library.revision); onChange(); }
    }
    catch (why) { setError(String(why)); }
    finally { setBusy(false); }
  }
  if (format) {
    return <Dialog title="Remove symbol library" busy={busy} error={error} showHelp={false} helpAvailable={false}
      submitLabel="Remove library" onCancel={onCancel} onSubmit={() => void apply()}>
      <p>Remove the saved {format} library <strong>{library.name}</strong> from this computer?</p>
      <p>Source files and components already placed in drafts stay unchanged.</p>
    </Dialog>;
  }

  return <>
    <Dialog title="Edit library" className={"parts-library library-editor" + (code ? " library-code" : "")} busy={busy} error={error}
      onKeyDown={event => {
        if (busy || event.nativeEvent.isComposing) { return; }
        const target = event.target as HTMLElement;
        const tabs = target.closest('[role=tablist]');
        if (tabs) {
          const buttons = [...tabs.querySelectorAll("button")];
          const from = buttons.indexOf(target as HTMLButtonElement);
          const step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
          const to = event.key === "Home" ? 0 : event.key === "End" ? buttons.length - 1 :
            step ? (from + step + buttons.length) % buttons.length : -1;
          if (to >= 0 && from >= 0) { event.preventDefault(); buttons[to].focus(); }
        }
        if (!code) { return; }
        if (event.key === "Escape") {
          event.preventDefault();
          send({ type: "Tab", code: null });
          document.getElementById(panel + "-fields")?.focus();
        }
        if (!event.ctrlKey && !event.metaKey) { return; }
        if (event.key === ",") { event.preventDefault(); setSettings(true); }
        if (event.key.toLowerCase() === "s" && !event.repeat) { send({ type: "Save" }); }
      }}
      showHelp={false} helpAvailable={false} onCancel={() => view ? send({ type: "Cancel" }) : onCancel()}
      onSubmit={() => send({ type: "Save" })} submitDisabled={view?.disabled ?? true}
      submitLabel={view?.label ?? "Save changes"}>
      <div ref={root} style={{ display: "contents" }}>
        {view && <Rsx view="LibraryEditorView" snapshot={{ ...view, panel, page, searchError, languages }} send={send} slots={{
          code: code && <ScriptEditor key={code.index} language={code.language} font={font} busy={busy}
            filename={[library.name, symbol?.name, fields[code.index].name].join(" / ")} dirty={view.dirty} value={fields[code.index].value}
            onChange={value => send({ type: "FieldValue", index: code.index, value })} />,
          ...Object.fromEntries(fields.map((field, index) => ["field" + index,
            <SourceEditor key={index} language={languages[index]} rows={languages[index] ? 6 : 1}
              aria-label={"Property value " + (index + 1)} value={field.value}
              onChange={event => send({ type: "FieldValue", index, value: event.target.value })} />])),
        }} />}
      </div>
    </Dialog>
    {settings && <EditorSettings font={font} onApply={setFont} onClose={() => setSettings(false)} />}
    {confirm && <Dialog title={confirm.title} busy={false} error="" showHelp={false} helpAvailable={false}
      submitLabel={confirm.label} onCancel={() => send({ type: "Dismiss" })}
      onSubmit={() => send({ type: "Confirm" })}><p>{confirm.message}</p></Dialog>}
  </>;
}
