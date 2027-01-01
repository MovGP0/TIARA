import { useRef, useState, type KeyboardEvent } from "react";
import type { AcBaseFunction } from "../analysis";
import { parameterDefaults, type BomHeadings } from "../bill-of-materials/types";
import * as bridge from "../bridge";
import { editorFont, FontControls, saveEditorFont } from "../python-shell/EditorSettings";
import { Dialog } from "../shared/Dialog";
import { setTheme, useBlackCanvas, useTheme, type Theme } from "../workbenchTheme";
import { applySheetPreferences, type SheetPreferences } from "./sheetPreferences";
import { setDisplay, useDisplayOptions } from "./display";
import { Rsx } from "../instruments/Rsx";
import { Icon } from "../Icon";
import { EnvironmentDialog } from "./EnvironmentDialog";
import { ColorSchemeDialog } from "./ColorSchemeDialog";
import { defaults, shapes, type ColorSchemes } from "./colorSchemes";
import "./editor-options.css";

export interface SchematicEditorOptions extends SheetPreferences
{
  acBaseFunction: AcBaseFunction;
  renumberOnPaste: boolean;
  autosaveMinutes: number;
  autosaveHistory: number;
  savePictureAsGif: boolean;
  resumeWorkspace?: boolean;
  compressTsc?: boolean;
  bomHeadings?: BomHeadings;
}

interface Props
{
  initial: SchematicEditorOptions;
  helpAvailable: boolean;
  onClose: () => void;
}

type Preferences = {
  options: SchematicEditorOptions;
  display: ReturnType<typeof useDisplayOptions>;
  theme: Theme;
  blackSheet: boolean;
  blackPlot: boolean;
};
type Action = { SaveQuery: boolean } | { SchemeResponse: ColorSchemes } | "ClearCommand";
type Command = { SaveCommand: { preferences: Preferences; close: boolean } } |
  { InvalidEvent: string } | { SchemeQuery: ColorSchemes } | "FoldersCommand" | "ScrollEvent" | "DirtyEvent";

export function EditorOptionsDialog({ initial, helpAvailable, onClose }: Props)
{
  const sheet = useBlackCanvas("schematic");
  const plot = useBlackCanvas("results");
  const display = useDisplayOptions();
  const theme = useTheme();
  const host = useRef<HTMLDivElement>(null);
  const [font, editFont] = useState(editorFont);
  const [applied, setApplied] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [foldersOpen, setFoldersOpen] = useState(false);
  const [schemes, setSchemes] = useState<ColorSchemes>();
  const [request, setRequest] = useState<{ sequence: number; action: Action }>();
  function ask(action: Action) {
    setRequest(previous => ({ sequence: (previous?.sequence ?? 0) + 1, action }));
  }
  function dirty() { setError(""); setApplied(false); }
  async function save({ options, display, theme, blackSheet, blackPlot }: Preferences, close: boolean) {
    try {
      await bridge.setSchematicEditorOptions(options);
      setDisplay(display);
      applySheetPreferences(options);
      setTheme(theme);
      if (sheet.black !== blackSheet) { sheet.toggle(); }
      if (plot.black !== blackPlot) { plot.toggle(); }
      saveEditorFont(font);
      if (close) { onClose(); }
      else { setApplied(true); }
    } catch (reason) { setError(String(reason)); }
    finally { setBusy(false); }
  }
  function submit(close: boolean) {
    if (!busy) { setBusy(true); setError(""); ask({ SaveQuery: close }); }
  }
  function dispatch(command: Command) {
    if (command === "FoldersCommand") { setFoldersOpen(true); }
    else if (command === "DirtyEvent") { dirty(); }
    else if (command === "ScrollEvent") {
      const panel = host.current?.querySelector<HTMLElement>(".settings-pages");
      if (panel) { panel.scrollTop = 0; }
      panel?.querySelector("[data-search-match]")?.scrollIntoView({ block: "nearest" });
      host.current?.querySelector('[aria-current="true"]')?.scrollIntoView({ block: "nearest" });
    }
    else if ("SchemeQuery" in command) { setSchemes(command.SchemeQuery); }
    else if ("InvalidEvent" in command) { setBusy(false); setError(command.InvalidEvent); }
    else { void save(command.SaveCommand.preferences, command.SaveCommand.close); }
  }
  function keys(event: KeyboardEvent<HTMLDialogElement>) {
    if (event.nativeEvent.isComposing) { return; }
    const input = host.current?.querySelector<HTMLInputElement>('input[type="search"]');
    if (!input) { return; }
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "f") {
      event.preventDefault(); input.focus(); input.select();
    } else if (event.key === "Escape" && input.value) {
      event.preventDefault(); ask("ClearCommand"); input.focus();
    } else if (event.target === input && event.key === "Enter") {
      event.preventDefault();
      const panel = host.current?.querySelector(".settings-pages");
      (panel?.querySelector("[data-search-match]") ?? panel)
        ?.querySelector<HTMLElement>("input:enabled, select:enabled, button:enabled")?.focus();
    }
  }
  return <><Dialog title="Editor Options" className="editor-options" busy={busy} error={error}
    initialFocus='input[type="search"]' onSubmit={() => submit(true)} onCancel={onClose}
    helpAvailable={helpAvailable} onKeyDown={keys}
    actions={<>{applied && <span role="status">Saved</span>}
      <button type="button" disabled={busy || applied} onClick={() => submit(false)}>Apply</button></>}
    onHelp={() => { void bridge.helpEditorOptions().catch(reason => setError(String(reason))); }}>
    <div ref={host}>
      <Rsx<Command> view="EditorOptionsDialog" send={dispatch} snapshot={{
        initial: { options: initial, display, theme, blackSheet: sheet.black, blackPlot: plot.black },
        request, defaults, shapes: shapes.map(([name]) => name), headings: parameterDefaults,
      }} slots={{
        search: <Icon name="search" />,
        font: <FontControls value={font} set={value => { editFont(value); dirty(); }} />,
      }} />
    </div>
  </Dialog>
  {foldersOpen && <EnvironmentDialog onClose={() => setFoldersOpen(false)} />}
  {schemes && <ColorSchemeDialog initial={schemes} onClose={updated => {
    if (updated) { ask({ SchemeResponse: updated }); }
    setSchemes(undefined);
  }} />}</>;
}
