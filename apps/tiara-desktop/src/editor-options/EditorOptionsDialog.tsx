import { useRef, useState } from "react";
import type { AcBaseFunction } from "../analysis";
import { parameterDefaults, type BomHeadings } from "../bill-of-materials/types";
import * as bridge from "../bridge";
import { editorFont, FontControls, saveEditorFont } from "../python-shell/EditorSettings";
import { Dialog } from "../shared/Dialog";
import { setTheme, useBlackCanvas, useTheme, type Theme } from "../workbenchTheme";
import { applySheetPreferences, type SheetPreferences } from "./sheetPreferences";
import { setDisplay, toggleDisplay, useDisplayOptions } from "./display";
import { SettingsBrowser, type SettingsPage } from "./SettingsBrowser";
import { EnvironmentDialog } from "./EnvironmentDialog";
import { ColorSchemeDialog } from "./ColorSchemeDialog";
import { available, followTheme, shapes, type ColorSchemes } from "./colorSchemes";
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

const switches = [
  ["grid", "Grid", "dots snap"], ["pins", "Pin markers", "terminals"],
  ["labels", "Labels", "component reference designators names"],
  ["values", "Values", "component quantity"], ["units", "Units", "electrical suffix ohms"],
  ["tolerance", "Tolerance", "percentage"], ["packageNumbers", "Package numbers", "pins pads footprint"],
] as const;

export function EditorOptionsDialog({ initial, helpAvailable, onClose }: Props)
{
  const [options, setOptions] = useState(() => ({ ...initial, savePictureAsGif: initial.savePictureAsGif === true }));
  const [minutes, setMinutes] = useState(String(initial.autosaveMinutes ?? 5));
  const [history, setHistory] = useState(String(initial.autosaveHistory ?? 5));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const saving = useRef(false);
  const [query, setQuery] = useState("");
  const [page, select] = useState("");
  const [display, editDisplay] = useState(useDisplayOptions());
  const [theme, editTheme] = useState(useTheme());
  const sheet = useBlackCanvas("schematic");
  const plot = useBlackCanvas("results");
  const [blackSheet, editSheet] = useState(sheet.black);
  const [blackPlot, editPlot] = useState(plot.black);
  const [font, editFont] = useState(editorFont);
  const [applied, setApplied] = useState(false);
  const [foldersOpen, setFoldersOpen] = useState(false);
  const [schemesOpen, setSchemesOpen] = useState(false);
  const colors = options.colorSchemes ?? followTheme;
  function chooseScheme(colorSchemes: ColorSchemes)
  {
    change({ colorSchemes });
    editSheet(false);
    setApplied(false);
    setError("");
  }
  function search(text: string) { setQuery(text); select(""); }
  function change(patch: Partial<SchematicEditorOptions>) { setOptions({ ...options, ...patch }); }
  function invalid(message: string)
  {
    setQuery(""); select("Autosave"); setError(message);
  }
  async function accept(close: boolean)
  {
    if (saving.current) { return; }
    if (!/^\d+$/.test(minutes) || Number(minutes) > 1440)
    {
      invalid("Enter a whole number of minutes from 0 to 1440.");
      return;
    }
    if (!/^\d+$/.test(history) || Number(history) < 1 || Number(history) > 100)
    {
      invalid("Keep between 1 and 100 autosave copies per document.");
      return;
    }
    saving.current = true;
    setBusy(true);
    setError("");
    try
    {
      await bridge.setSchematicEditorOptions({ ...options, autosaveMinutes: Number(minutes), autosaveHistory: Number(history) });
      setDisplay(display);
      applySheetPreferences(options);
      setTheme(theme);
      if (sheet.black !== blackSheet) { sheet.toggle(); }
      if (plot.black !== blackPlot) { plot.toggle(); }
      saveEditorFont(font);
      if (close) { onClose(); }
      else { setApplied(true); }
    }
    catch (reason) { setError(String(reason)); }
    finally { saving.current = false; setBusy(false); }
  }

  const pages: SettingsPage[] = [
    { title: "Appearance", rows: [
      { keywords: "theme light dark high contrast colors", control:
        <label>Theme<select value={theme} onChange={event => editTheme(event.target.value as Theme)}>
          <option value="light">Light</option><option value="dark">Dark</option><option value="contrast">High contrast</option>
        </select></label> },
      { keywords: "black schematic background canvas", control:
        <label><input type="checkbox" checked={blackSheet} onChange={() => editSheet(!blackSheet)} />Black schematic background</label> },
      { keywords: "black results background plot", control:
        <label><input type="checkbox" checked={blackPlot} onChange={() => editPlot(!blackPlot)} />Black results background</label> },
      { keywords: "schematic editor color scheme colour palette advanced edit preview white black background wires", control: <>
        <div className="scheme-select">
          <label htmlFor="sheet-scheme">Schematic color scheme</label>
          <select id="sheet-scheme" value={colors.active ?? ""} onChange={event => chooseScheme({ ...colors, active: event.target.value || null })}>
            <option value="">Follow workbench</option>
            {available(colors).map(item => <option key={item.id} value={item.id}>{item.name}</option>)}
          </select>
          <button type="button" className="scheme-button" onClick={() => setSchemesOpen(true)}>Edit schemes…</button>
        </div>
        {blackSheet && <small>Black schematic background overrides the scheme. Choosing a scheme clears that override.</small>}
      </> },
      { keywords: "autoshape automatic generated symbol color colour scheme palette macro artwork", control: <>
        <label>Autoshape color scheme
          <select value={colors.autoShape} onChange={event => change({ colorSchemes: { ...colors, autoShape: Number(event.target.value) } })}>
            {shapes.map(([name], index) => <option key={name} value={index}>{name}</option>)}
          </select>
        </label>
        <small>Applies to generated symbols for components without artwork.</small>
      </> },
    ] },
    { title: "Startup", rows: [
      { keywords: "continue where you left off reopen restore resume saved workspace circuits active tabs session start new blank", control: <>
        <label><input type="checkbox" checked={options.resumeWorkspace === true} aria-describedby="resume-workspace-note"
          onChange={event => change({ resumeWorkspace: event.target.checked })} />Continue where you left off</label>
        <small id="resume-workspace-note">When you exit, remember the paths of saved circuits and the active tab. Next time, reopen them from disk. Turn this off to forget the list and start with a blank sheet.</small>
      </> },
    ] },
    { title: "Folders", rows: [
      { keywords: "environment variables paths settings private shared common temporary temp catalog catalogue folders", control: <>
        <button type="button" className="environment-button" onClick={() => setFoldersOpen(true)}>Environment variables…</button>
        <small>View and copy the paths TIARA uses for settings, catalogs and temporary files.</small>
      </> },
    ] },
    { title: "Schematic display", rows: switches.map(([key, title, aliases]) => ({
      keywords: title + " " + aliases, control: <label>
        <input type="checkbox" checked={!!display[key]} disabled={!display.values && (key === "units" || key === "tolerance")}
          onChange={() => editDisplay(toggleDisplay(display, key))} />{title}
        {!display.values && (key === "units" || key === "tolerance") && <small>Enable Values first</small>}
      </label>,
    })) },
    { title: "Editing", rows: [
      { keywords: "measurement units millimeter millimetre mm inch inches metric imperial paper page setup margin position coordinates", control: <>
        <div role="group" aria-label="Measurement units">Measurement units
          <label><input type="radio" name="measurement-unit" checked={options.measurementUnit === "inch"}
            onChange={() => change({ measurementUnit: "inch" })} />Inches</label>
          <label><input type="radio" name="measurement-unit" checked={options.measurementUnit !== "inch"}
            onChange={() => change({ measurementUnit: "mm" })} />Millimetres</label>
        </div>
        <small>Changes the sheet coordinates in the status bar and the dimensions in Page Setup. Grid positions stay the same.</small>
      </> },
      { keywords: "schematic mouse wheel operating mode scroll pan zoom cursor touchpad horizontal", control: <>
        <div role="group" aria-label="Mouse wheel">Mouse wheel
          <label><input type="radio" name="mouse-wheel" checked={options.mouseWheelZooming === false}
            onChange={() => change({ mouseWheelZooming: false })} />Scroll</label>
          <label><input type="radio" name="mouse-wheel" checked={options.mouseWheelZooming !== false}
            onChange={() => change({ mouseWheelZooming: true })} />Zoom</label>
        </div>
        <small>Ctrl+wheel zooms at the pointer in either mode. In Scroll mode, hold Shift to scroll horizontally.</small>
      </> },
      { keywords: "renumber components on paste clipboard references", control:
        <label><input type="checkbox" checked={options.renumberOnPaste}
          onChange={event => change({ renumberOnPaste: event.target.checked })} />Renumber Components on Paste</label> },
      { keywords: "save compressed uncompressed project files tsc compression zlib native circuit raw storage autosave", control: <>
        <label><input type="checkbox" checked={options.compressTsc !== false} aria-describedby="compress-tsc-note"
          onChange={event => change({ compressTsc: event.target.checked })} />Compress TSC project files</label>
        <small id="compress-tsc-note">Applies to the next save and to recovery copies of .tsc circuits. Clear this to write uncompressed files. TIARA can open both formats.</small>
      </> },
      { keywords: "save new bitmap pictures as gif images encoding raster palette paste import", control: <>
        <label><input type="checkbox" checked={options.savePictureAsGif} aria-describedby="save-picture-as-gif-note"
          onChange={event => change({ savePictureAsGif: event.target.checked })} />Save new bitmap pictures as GIF</label>
        <small id="save-picture-as-gif-note">Applies to raster pictures imported or bitmaps pasted from now on. Pictures already on the sheet are unchanged. GIF uses a limited palette of 256 colours, so photographs and gradients can lose detail.</small>
      </> },
    ] },
    { title: "Autosave", rows: [
      { keywords: "interval minutes automatic save timer recovery backup", control: <>
        <label>Interval (minutes)<input type="number" min={0} max={1440} required value={minutes} aria-describedby="autosave-note"
          onChange={event => setMinutes(event.target.value)} /></label>
        <small id="autosave-note">Set the interval to 0 to turn autosave off. Save each schematic or board under a name other than Noname first. Open copies from File → Recover autosave…</small>
      </> },
      { keywords: "copies per document history recovery backup versions", control:
        <label>Copies per document<input type="number" min={1} max={100} required value={history}
          onChange={event => setHistory(event.target.value)} /></label> },
    ] },
    { title: "Analysis", rows: [
      { keywords: "base function for AC nodal sine cosine phase", control: <>
        <div role="group" aria-label="Base function for AC">Base function for AC
          {(["sine", "cosine"] as const).map(value => <label key={value}>
            <input type="radio" name="ac-base-function" value={value}
              checked={options.acBaseFunction === value} onChange={() => change({ acBaseFunction: value })} />
            {value === "sine" ? "Sine" : "Cosine"}</label>)}
        </div>
        <small>Applies to new AC nodal analyses.</small>
      </> },
    ] },
    { title: "Component Parameter Names", rows: parameterDefaults.map((fallback, index) => ({
      keywords: "BOM bill of materials properties headings parameter #" + (index + 1) + " " + fallback,
      control: <><label>Parameter #{index + 1}
        <input value={options.bomHeadings?.[index] ?? ""} placeholder={fallback} onChange={event => {
          const bomHeadings: BomHeadings = options.bomHeadings ? [...options.bomHeadings] : ["", "", "", ""];
          bomHeadings[index] = event.target.value;
          change({ bomHeadings });
        }} /></label>
        {index === 3 && <small>These names appear in Properties and the Bill of Materials for all designs. Leave a field blank to use its default name.</small>}
      </>,
    })) },
    { title: "Code editor", rows: [
      { keywords: "font family size bold italic style text python vhdl verilog spice", control: <>
        <FontControls value={font} set={value => { editFont(value); setApplied(false); }} />
        <small>Applies to new scripts and component code sessions. Existing notes keep their saved style.</small>
      </> },
    ] },
  ];
  return <><Dialog title="Editor Options" className="editor-options" busy={busy} error={error} initialFocus='input[type="search"]'
    onSubmit={() => { void accept(true); }} onCancel={onClose} helpAvailable={helpAvailable}
    onKeyDown={event => {
      if (event.nativeEvent.isComposing) { return; }
      const input = event.currentTarget.querySelector<HTMLInputElement>('input[type="search"]')!;
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "f") {
        event.preventDefault(); input.focus(); input.select();
      } else if (event.key === "Escape" && query) {
        event.preventDefault(); search(""); input.focus();
      }
    }}
    actions={<>{applied && <span role="status">Saved</span>}
      <button type="button" disabled={busy || applied} onClick={() => { void accept(false); }}>Apply</button></>}
    onHelp={() => { void bridge.helpEditorOptions().catch((reason) => setError(String(reason))); }}>
    <div onChange={event => {
      if ((event.target as HTMLInputElement).type !== "search") { setError(""); setApplied(false); }
    }}>
      <SettingsBrowser pages={pages} query={query} page={page} select={select} search={search} />
    </div>
  </Dialog>
  {foldersOpen && <EnvironmentDialog onClose={() => setFoldersOpen(false)} />}
  {schemesOpen && <ColorSchemeDialog initial={colors} onClose={updated => {
    if (updated) { chooseScheme(updated); }
    setSchemesOpen(false);
  }} />}</>;
}
