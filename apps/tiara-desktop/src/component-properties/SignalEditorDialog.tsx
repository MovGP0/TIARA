import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { chooseAxisFont, openPwlSignal, previewComponentSignal, pwlSignalOptions, savePwlSignal } from "../bridge";
import type { PwlOptions } from "../bridge";
import { fontStyle } from "../analysis-results/axes";
import type { AxisFont } from "../analysis-results/axes";
import { Dialog } from "../shared/Dialog";
import { ObjectMenu } from "../shared/ObjectMenu";
import type { ObjectMenuPosition } from "../shared/ObjectMenu";
import type { GeneratorPreview, GeneratorSignal, GeneratorSignalKind } from "../types";
import { SignalFontDialog } from "./SignalFontDialog";
import { PwlOptionsDialog } from "./PwlOptionsDialog";
import { InterpreterSignalDialog, initialSignalProgram } from "./InterpreterSignalDialog";
import { WavSignalFields } from "./WavSignalFields";
import "./signal-editor.css";

import { Rsx } from "../instruments/Rsx";

export const signalShapes: Record<GeneratorSignalKind, { label: string }> = {
  pulse: { label: "Pulse" }, unitStep: { label: "Unit step" }, trapezoidal: { label: "General trapezoidal" },
  sine: { label: "Sine" }, square: { label: "Square" }, triangle: { label: "Triangle" }, cosine: { label: "Cosine" },
  program: { label: "Interpreter program" }, piecewiseLinear: { label: "Piecewise linear" },
  wav: { label: "WAV file" }, noise: { label: "Noise" }
};
const shapes = Object.entries(signalShapes).map(([kind, { label }]) => [kind, label]);
const { source, end, subdivisions } = initialSignalProgram;
const programDefaults = [source, end, subdivisions];

type EditorEvent = "New" | "Cancel" | { Replace: GeneratorSignal } | { Generated: string }
  | { Loaded: [string, string] } | { Saved: [string, boolean] } | { Save: boolean };
type EditorCommand = "Open" | "Options" | "Font" | "Focus" | { Draft: GeneratorSignal }
  | { Program: boolean } | { Confirm: boolean } | { Save: { rename: boolean; reset: boolean; repeat: boolean } };

interface Props {
  session: string; bias: string; initial: GeneratorSignal; unit: "V" | "A"; helpAvailable: boolean;
  onAccept: (signal: GeneratorSignal) => void; onCancel: () => void; onHelp: () => void;
}

type PreviewResult = { draft: GeneratorSignal } & ({ preview: GeneratorPreview } | { error: string });

export function SignalEditorDialog(props: Props) {
  return <Editor key={JSON.stringify([props.session, props.initial])} {...props} />;
}

function Editor({ session, bias, initial, unit, helpAvailable, onAccept, onCancel, onHelp }: Props) {
  const [draft, setDraft] = useState(initial);
  const { kind, values } = draft;
  const [result, setResult] = useState<PreviewResult>();
  const [event, setEvent] = useState<[number, EditorEvent]>();
  const dispatch = (action: EditorEvent) => setEvent(previous => [(previous?.[0] ?? 0) + 1, action]);
  const [existingPwl, setExistingPwl] = useState(false);
  const [fileBusy, setFileBusy] = useState(false);
  const [fileError, setFileError] = useState("");
  const [confirmNew, setConfirmNew] = useState(false);
  const [editingProgram, setEditingProgram] = useState(false);
  const [program, setProgram] = useState(initialSignalProgram);
  const [options, setOptions] = useState<PwlOptions>();
  const host = useRef<HTMLDivElement>(null);
  const editor = () => host.current?.querySelector("textarea");
  const [menu, setMenu] = useState<ObjectMenuPosition>();
  const [sourceFont, setSourceFont] = useState<AxisFont>({
    family: "Consolas", sizePoints: 10, bold: false, italic: false, underline: false, strikeout: false, color: null
  });
  const [fontBusy, setFontBusy] = useState(false);
  const [fontError, setFontError] = useState("");
  const restoreSourceFocus = useRef(false);
  const current = result?.draft === draft ? result : undefined;
  const preview = current && "preview" in current ? current.preview : undefined;

  useLayoutEffect(() =>
  {
    if (restoreSourceFocus.current && !fontBusy && !fontError && !options)
    {
      restoreSourceFocus.current = false;
      editor()?.focus();
    }
  }, [fontBusy, fontError, options]);

  useEffect(() =>
  {
    let active = true;
    const timer = window.setTimeout(() =>
    {
      void previewComponentSignal(session, bias, draft).then(
        (preview) => { if (active) { setResult({ draft, preview }); } },
        (reason) => { if (active) { setResult({ draft, error: String(reason) }); } }
      );
    }, 100);
    return () => { active = false; window.clearTimeout(timer); };
  }, [session, bias, draft]);

  async function loadPwl()
  {
    setFileBusy(true);
    setFileError("");
    try
    {
      const file = await openPwlSignal(session);
      if (file) { dispatch({ Loaded: [file.name, file.text] }); }
    }
    catch (why) { setFileError(String(why)); }
    finally { setFileBusy(false); }
  }

  async function savePwl(rename: boolean, reset: boolean, repeat: boolean) {
    setFileBusy(true);
    setFileError("");
    try {
      const name = await savePwlSignal(session, values[0], rename, repeat);
      if (name) { dispatch({ Saved: [name, reset] }); }
    } catch (why) { setFileError(String(why)); }
    finally { setFileBusy(false); }
  }

  async function openOptions()
  {
    setFileBusy(true);
    try { setOptions(await pwlSignalOptions(values[0], null)); }
    catch (why) { setFileError(String(why)); }
    finally { setFileBusy(false); }
  }

  // FUN_01127440 edits presentation only. In particular, keep the same
  // waveform draft so the preview and file checkpoints remain current.
  async function setFont()
  {
    const area = editor();
    if (!area || fileBusy || confirmNew || restoreSourceFocus.current) { return; }
    restoreSourceFocus.current = true;
    setFontBusy(true);
    try
    {
      const selected = await chooseAxisFont(sourceFont, getComputedStyle(area).getPropertyValue("--text").trim());
      if (selected) { setSourceFont(selected); }
    }
    catch (why) { setFontError(String(why)); }
    finally { setFontBusy(false); }
  }

  function send(command: EditorCommand) {
    if (command === "Focus") { host.current?.querySelector("select")?.focus(); }
    else if (command === "Font") { void setFont(); }
    else if (command === "Options") { void openOptions(); }
    else if (command === "Open") { void loadPwl(); }
    else if ("Save" in command) { void savePwl(command.Save.rename, command.Save.reset, command.Save.repeat); }
    else if ("Confirm" in command) { setConfirmNew(command.Confirm); }
    else if ("Draft" in command) { setFileError(""); setDraft(command.Draft); }
    else {
      if (kind === "program") {
        const [source, end, subdivisions] = values;
        setProgram({ source, start: "0", end, subdivisions });
      }
      setExistingPwl(command.Program);
      setEditingProgram(true);
    }
  }

  const style = fontStyle(sourceFont);
  const font = `font-family:${sourceFont.family}, monospace;font-size:${style.fontSize};font-weight:${style.fontWeight};`
    + `font-style:${style.fontStyle};text-decoration:${style.textDecoration};color:${sourceFont.color ?? "var(--text)"}`;
  return <><Dialog title="Signal Editor" className="signal-editor" busy={fileBusy || fontBusy} submitDisabled={!preview || confirmNew}
    error={(["piecewiseLinear", "wav"].includes(kind) && fileError) || (current && "error" in current ? current.error : "")}
    onCancel={() => { if (confirmNew) { dispatch("Cancel"); } else { onCancel(); } }} onSubmit={() => onAccept(draft)}
    helpAvailable={helpAvailable} onHelp={onHelp} initialFocus="select" onKeyDown={(e) => {
      if (kind !== "piecewiseLinear" || fileBusy || fontBusy || confirmNew || !(e.ctrlKey || e.metaKey)) { return; }
      switch (e.key.toLowerCase()) {
        case "n": dispatch("New"); break;
        case "o": void loadPwl(); break;
        case "s": dispatch({ Save: e.shiftKey }); break;
      }
    }}>
    <div ref={host} style={{ display: "contents" }} onContextMenu={e => {
      if (kind !== "piecewiseLinear" || !(e.target instanceof HTMLTextAreaElement)) { return; }
      e.preventDefault();
      const rect = e.target.getBoundingClientRect();
      setMenu({ source: e.target, x: e.clientX || rect.left + 12, y: e.clientY || rect.top + 12 });
    }}>
      <Rsx view="SignalEditor" snapshot={{ initial, shapes, program: programDefaults, event, unit, preview, pending: !current, font }}
        send={send} slots={{ wav: kind === "wav" && <WavSignalFields session={session} values={values} unit={unit}
          channels={preview?.wav_channels} setBusy={setFileBusy} setError={setFileError}
          onChange={values => dispatch({ Replace: { kind: "wav", values } })} /> }} />
    </div>
    {menu && <ObjectMenu position={menu} label="PWL text" onClose={() => setMenu(undefined)}
      actions={[{ label: "Set Font…", run: () => { void setFont(); } }, { label: "Options…", run: () => { void openOptions(); } }]} />}
  </Dialog>
  {editingProgram && <InterpreterSignalDialog session={session} program={program} setProgram={setProgram}
    existingPwl={existingPwl} onCancel={() => setEditingProgram(false)}
    renderPreview={points => <Rsx view="SignalPreview" snapshot={{ unit, points }} />}
    onUseProgram={() => {
      dispatch({ Replace: { kind: "program", values: [program.source, program.end, program.subdivisions] } });
      setEditingProgram(false);
    }}
    onAccept={text => { dispatch({ Generated: text }); setEditingProgram(false); }} />}
  {options && <PwlOptionsDialog initial={options} repeat={values[1]} onCancel={() => setOptions(undefined)}
    onAccept={(text, repeat) =>
    {
      // FUN_01126a70 re-evaluates the source only after OK, even for an
      // unchanged table whose linked FILE may have changed on disk.
      dispatch({ Replace: { kind: "piecewiseLinear", values: [text, repeat] } });
      restoreSourceFocus.current = true;
      setOptions(undefined);
    }} />}
  {fontError && <SignalFontDialog initial={sourceFont} reason={fontError} onClose={(font) =>
  {
    if (font) { setSourceFont(font); }
    setFontError("");
  }} />}</>;
}
