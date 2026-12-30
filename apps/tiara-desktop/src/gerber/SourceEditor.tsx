import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { saveGerberSource, updateGerberSource } from "../bridge";
import { Dialog } from "../shared/Dialog";
import { SourceText } from "./SourceText";
import type { GerberLayer } from "./types";
import "./source-editor.css";

export interface BufferInfo {
  index: number;
  name: string;
  language: "gerber" | "excellon" | "json";
  text: string;
  revision: number;
}
export interface BufferStatus {
  dirty: boolean;
  busy: boolean;
  ready: boolean;
}
interface Props {
  session: string;
  file: BufferInfo;
  active: boolean;
  closeRequest: number;
  onClose: () => void;
  onStatus: (status: BufferStatus) => void;
  onDraw: (geometry: GerberLayer["geometry"]) => void;
}

const normalize = (text: string) => text.replace(/\r\n?/g, "\n");

export function SourceEditor({ session, file, active, closeRequest, onClose, onStatus, onDraw }: Props) {
  const { index, name, language } = file;
  const manifest = language === "json";
  const [saved, setSaved] = useState(() => normalize(file.text));
  const [text, setText] = useState(saved);
  const [diagnostic, setDiagnostic] = useState("");
  const [notice, setNotice] = useState("");
  const [saveError, setSaveError] = useState("");
  const [checking, setChecking] = useState(false);
  const [saving, setSaving] = useState(false);
  const [confirm, setConfirm] = useState(false);
  const [discarding, setDiscarding] = useState(false);
  const [generation, setGeneration] = useState(0);
  const current = useRef(0);
  const revision = useRef(file.revision);
  const savedBytes = useRef(file.text);
  const newline = useRef(file.text.match(/\r\n?|\n/)?.[0] ?? "\n");
  const queue = useRef(Promise.resolve());
  const dirty = saved !== text;
  const ready = !checking && !diagnostic;
  const busy = saving || discarding;
  const root = useRef<HTMLElement>(null);

  useLayoutEffect(() => onStatus({ dirty, busy, ready }), [dirty, busy, ready]);
  useLayoutEffect(() => {
    if (active && !document.querySelector("dialog[open]")) { root.current?.querySelector("textarea")?.focus(); }
  }, [active]);

  function change(next: string) {
    setText(next);
    setChecking(true);
    setDiagnostic("");
    setSaveError("");
    setNotice("");
    setGeneration(++current.current);
  }
  // Serialize revisions for this layer only. An obsolete successful parse
  // advances native ownership but never replaces a newer draft on screen.
  useEffect(() => {
    if (!generation) { return; }
    let live = true;
    const timer = window.setTimeout(() => {
      queue.current = queue.current.then(async () => {
        const latest = () => live && current.current === generation;
        if (!latest()) { return; }
        try {
          const bytes = text === saved ? savedBytes.current : text.replaceAll("\n", newline.current);
          const result = await updateGerberSource(session, index, revision.current, bytes);
          revision.current = result.revision;
          if (!latest()) { return; }
          onDraw(result.geometry);
          if (discarding) { onClose(); }
        } catch (reason) {
          if (latest()) { setDiagnostic(String(reason)); setDiscarding(false); }
        } finally {
          if (latest()) { setChecking(false); }
        }
      });
    }, discarding || !dirty ? 0 : 220);
    return () => { live = false; clearTimeout(timer); };
  }, [generation]);

  const lastClose = useRef(0);
  useEffect(() => {
    if (lastClose.current === closeRequest) { return; }
    lastClose.current = closeRequest;
    if (dirty || !ready) { setConfirm(true); } else { onClose(); }
  }, [closeRequest]);

  async function save(close = false) {
    if (manifest || busy || !ready) { return; }
    setSaving(true);
    setSaveError("");
    setNotice("");
    try {
      const path = await saveGerberSource(session, index, revision.current);
      if (path === null) { return; }
      if (dirty) { savedBytes.current = text.replaceAll("\n", newline.current); }
      setSaved(text);
      setNotice("Saved as " + path);
      if (close) { onClose(); }
    } catch (reason) { setSaveError("Save failed. " + String(reason)); }
    finally { setSaving(false); }
  }
  return <section ref={root} className="gerber-source" aria-label={"Source editor " + name}
    onKeyDown={event => {
      event.stopPropagation();
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "s") {
        event.preventDefault();
        if (!event.repeat) { void save(); }
      }
    }}>
    <div className="source-actions">
      <strong>{{ gerber: "Gerber", excellon: "Excellon", json: "Gerber job · JSON" }[language]}</strong>
      <span className="toolbar-spacer" />
      {manifest ? <span>Read-only</span> : <>
        <button type="button" disabled={busy || (!dirty && ready)} onClick={() => change(saved)}>Revert</button>
        <button type="button" className="primary" disabled={busy || !ready} title="Save original-format source as a copy (Ctrl+S)"
          onClick={() => void save()}>Save As…</button>
      </>}
    </div>
    <SourceText text={text} name={name} language={language} readOnly={manifest || busy} onChange={change} />
    {!manifest && (saveError ? <div role="alert">{saveError}</div> :
      diagnostic ? <div role="alert">Showing last valid artwork. {diagnostic}</div>
      : <div role="status">{checking ? "Checking source…" : notice || "Live preview"}</div>)}
    {confirm && <Dialog title={"Save changes to " + name + "?"} busy={busy} error={saveError || diagnostic}
      helpAvailable={false} showHelp={false} onCancel={() => setConfirm(false)} submitLabel="Save As…"
      submitDisabled={!ready} onSubmit={() => void save(true)}
      actions={<button type="button" disabled={busy} onClick={() => {
        setConfirm(false); setDiscarding(true); change(saved);
      }}>Discard</button>}>
      Discard restores the last saved source and drawing for this layer.
    </Dialog>}
  </section>;
}
