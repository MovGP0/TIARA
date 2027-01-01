import { useId, useState } from "react";
import { Dialog } from "../shared/Dialog";
import { parameterHeadings } from "../bill-of-materials/types";
import { openPsgFile, savePsgFile } from "../bridge";
import type { ComponentProperties, GeneratorSignal, PulseDraft, StorageStartup } from "../types";
import { PulseSequence } from "./PulseSequence";
import { SignalEditorDialog, signalShapes } from "./SignalEditorDialog";
import { DraftSourceEditor } from "./DraftSourceEditor";
import { Rsx } from "../instruments/Rsx";
import { draftRail } from "../draftSymbols";
import { RailValueField } from "./RailValueField";

interface Props
{
  properties: ComponentProperties; busy: boolean; helpAvailable: boolean;
  onSubmit: (label: string, value: string, signal?: GeneratorSignal, startup?: StorageStartup, pulse?: PulseDraft,
    switchHigh?: boolean, speakerIo?: ComponentProperties["speaker_io"], fault?: ComponentProperties["fault"],
    bomParameters?: ComponentProperties["bom_parameters"], moduleName?: string) => Promise<string | null>;
  onCancel: () => void; onHelp: () => void;
}

export function ComponentPropertiesDialog({ properties, busy, helpAvailable, onSubmit, onCancel, onHelp }: Props)
{
  const [label, setLabel] = useState(properties.part.label);
  const editor = properties.value_editor;
  const rail = editor?.kind === "plain" ? draftRail(properties.part) : undefined;
  const [value, setValue] = useState(properties.part.value || rail?.label || "");
  const track = editor?.kind === "potentiometer" ? editor : undefined;
  const [resistance, setResistance] = useState(track?.resistance ?? "");
  const [wiper, setWiper] = useState(track?.wiper ?? "");
  const [signal, setSignal] = useState(properties.generator_signal);
  const [startup, setStartup] = useState(properties.storage_startup);
  const [fault, setFault] = useState(properties.fault);
  const [bomParameters, setBomParameters] = useState(properties.bom_parameters);
  const headings = parameterHeadings(properties.bom_headings);
  const [moduleName, setModuleName] = useState(properties.module_name);
  const moduleHint = useId();
  const faultHint = useId();
  const [switchHigh, setSwitchHigh] = useState(properties.switch_high);
  const [speakerIo, setSpeakerIo] = useState(properties.speaker_io);
  const original = properties.digital_pulse;
  const [pulse, setPulse] = useState(original?.rows);
  const [repeat, setRepeat] = useState(!!original?.repeatFrom);
  const [rowText, setRowText] = useState(String(original?.repeatFrom || 1));
  const [pulseFile, setPulseFile] = useState("");
  const [choosingFile, setChoosingFile] = useState(false);
  const [editingSignal, setEditingSignal] = useState(false);
  const [error, setError] = useState("");
  const [editingDraft, setEditingDraft] = useState(false);
  // Draft (.tsm) V/I sources edit their SPICE value text; native .TSC
  // generators keep their structured signal and never use this path.
  const draftUnit = signal ? undefined : properties.draft_source_unit;
  const voltageStartup = properties.part.kind === "C" || properties.part.kind === "ChargedCapacitor";
  const valueLabel = startup ? (voltageStartup ? "Capacitance (F)" : "Inductance (H)")
    : speakerIo !== undefined ? "Resistance (Ω)"
    : properties.impedance_frequency_editable ? "Test frequency (Hz)"
    : signal ? "DC level" : editor?.kind === "diodeModel" ? "Model"
    : properties.part.kind === "Nodeset1" ? "Voltage (V)" : "Value";
  const initial = properties.generator_signal;
  const changedSignal = signal && initial && (signal.kind !== initial.kind
    || signal.values.length !== initial.values.length
    || signal.values.some((text, index) => text !== initial.values[index])) ? signal : undefined;
  const changedStartup = startup && (startup.enabled !== properties.storage_startup?.enabled
    || startup.value !== properties.storage_startup?.value) ? startup : undefined;
  // PsgForm Repeat (FUN_013f8f20). Initialize from the draft without firing
  // the change handler. Disabling writes zero while retaining the typed row.
  const repeatFrom = repeat ? Number(rowText) : 0;
  function toggleRepeat(enabled: boolean)
  {
    setRepeat(enabled);
    setError("");
  }

  async function submit()
  {
    if (pulse && repeat && (!/^\d+$/.test(rowText) || !Number.isSafeInteger(repeatFrom)
      || repeatFrom < 1 || repeatFrom >= pulse.length))
    {
      setError("Repeat from row must be a whole row number before the last row.");
      return;
    }
    const changedPulse = pulse && original && (repeatFrom !== original.repeatFrom || pulse.length !== original.rows.length
      || pulse.some((row, i) => row.time !== original.rows[i].time || row.level !== original.rows[i].level))
      ? { rows: pulse, repeatFrom } : undefined;
    // Keep an untouched expression verbatim, including an implicit 50% position.
    const changedTrack = track && (resistance !== track.resistance || wiper !== track.wiper);
    if (changedTrack && (!resistance.trim() || /%$/.test(resistance.trim()) || /[%\s]/.test(wiper.trim())))
    {
      setError("Enter a resistance and an optional wiper percentage without the % sign.");
      return;
    }
    const edited = changedTrack ? resistance.trim() + (wiper.trim() ? ` ${wiper.trim()}%` : "") : value;
    const changedFault = fault === properties.fault ? undefined : fault;
    const changedBom = bomParameters?.some((text, index) => text !== properties.bom_parameters?.[index]) ? bomParameters : undefined;
    const changedModule = moduleName === properties.module_name ? undefined : moduleName;
    const why = await onSubmit(label, edited, changedSignal, changedStartup, changedPulse,
      switchHigh, speakerIo, changedFault, changedBom, changedModule);
    if (why) { setError(why); }
  }

  async function choosePulseFile(action: "load" | "save")
  {
    if (!pulse || choosingFile || busy) { return; }
    setChoosingFile(true);
    try
    {
      if (action === "load")
      {
        const loaded = await openPsgFile(properties.session);
        if (!loaded) { return; }
        setPulse(loaded.rows);
        setPulseFile(loaded.name);
      }
      else
      {
        const saved = await savePsgFile(properties.session, pulse);
        if (!saved) { return; }
        setPulseFile(saved);
      }
      setError("");
    }
    catch (why) { setError(String(why)); }
    finally { setChoosingFile(false); }
  }

  return <>
    <Dialog title={`Properties of ${rail?.name ?? properties.part.kind}`} busy={busy || choosingFile} error={error} onCancel={onCancel} onHelp={onHelp} helpAvailable={helpAvailable}
      onSubmit={() => void submit()}>
      <label className="dialog-field">{rail ? "Reference" : "Label"}<input value={label} maxLength={256} onChange={(event) => { setLabel(event.target.value); setError(""); }} /></label>
      {properties.part.catalogue && <div className="dialog-field">Catalogue model
        <output>{properties.part.catalogue.name} · {properties.part.catalogue.catalogue}</output>
      </div>}
      {switchHigh !== undefined ? <label className="dialog-field">Saved logic level
        <select value={switchHigh ? "1" : "0"} onChange={event => { setSwitchHigh(event.target.value === "1"); setError(""); }}>
          <option value="0">0 · Low</option>
          <option value="1">1 · High</option>
        </select>
      </label> : pulse ? <PulseSequence rows={pulse} fileName={pulseFile} onFile={(action) => void choosePulseFile(action)}
        repeat={repeat} rowText={rowText} onRepeat={toggleRepeat} onRowText={(text) => { setRowText(text); setError(""); }}
        onChange={(rows) => { setPulse(rows); setError(""); }} />
        : properties.digital_pulse_error ? <p role="status">Pulse sequence unavailable ({properties.digital_pulse_error}). You can still edit the label.</p>
        : properties.impedance_frequency_editable === false ? <p role="status">Test frequency unavailable for this meter format. You can still edit the label.</p>
        : editor?.kind === "readOnly" ? <p role="status">This component has no editable value. You can still edit the label.</p>
        : rail ? <RailValueField dialog rail={rail} value={value} onChange={event => { setValue(event.target.value); setError(""); }} />
        : track ? <>
          <label className="dialog-field">Total resistance (Ω)<input value={resistance} maxLength={256}
            onChange={event => { setResistance(event.target.value); setError(""); }} /></label>
          <label className="dialog-field">Wiper position (%)<input value={wiper} maxLength={256} placeholder="50"
            onChange={event => { setWiper(event.target.value); setError(""); }} /></label>
          <small>Enter 0 to 100. A blank wiper position uses 50%.</small>
        </>
        : <label className="dialog-field">{valueLabel}<input value={value} maxLength={256} onChange={(event) => { setValue(event.target.value); setError(""); }} /></label>}
      {speakerIo !== undefined && <>
        <label className="dialog-field">Speaker I/O
          <select aria-label="Speaker I/O" value={speakerIo}
            onChange={event => { setSpeakerIo(event.target.value as ComponentProperties["speaker_io"]); setError(""); }}>
            <option value="none">None</option>
            <option value="mono">Mono</option>
            <option value="left">Left</option>
            <option value="right">Right</option>
          </select>
        </label>
        <small>Choose the audio channel for transient analysis. None keeps the resistive load and disables audio output.</small>
      </>}
      {editor?.kind === "numericPassive" && <small>This record stores a number. For example, 2.2k is saved as 2200. M means mega and m means milli.</small>}
      {editor?.kind === "diodeModel" && <small>Use one model name. Simulation requires a resolved model.</small>}
      {startup && <>
        {properties.storage_startup_can_disable !== false &&
          <label><input type="checkbox" checked={startup.enabled}
            onChange={(event) => { setStartup({ ...startup, enabled: event.target.checked }); setError(""); }} /> Use saved initial condition</label>}
        <label className="dialog-field">{voltageStartup ? "Initial voltage (V)" : "Initial current (A)"}
          <input value={startup.value} maxLength={256} disabled={!startup.enabled}
            onChange={(event) => { setStartup({ ...startup, value: event.target.value }); setError(""); }} /></label>
      </>}
      {fault !== undefined && <>
        <label className="dialog-field">Fault
          <select value={fault} aria-describedby={faultHint}
            onChange={event => { setFault(event.target.value as ComponentProperties["fault"]); setError(""); }}>
            <option value="normal">Normal</option>
            <option value="open">Open circuit</option>
            <option value="short">Short circuit</option>
          </select>
        </label>
        <small id={faultHint}>Turn on Analysis → Faults enabled to simulate the saved fault.</small>
      </>}
      {signal && <div className="dialog-field">Signal
        <button className="signal-property" type="button" aria-label="Edit signal" onClick={() => setEditingSignal(true)}>{signalShapes[signal.kind].label}…</button>
      </div>}
      {draftUnit && <div className="dialog-field">Signal
        <button className="signal-property" type="button" aria-label="Edit signal" onClick={() => setEditingDraft(true)}><Rsx view="DraftSummary" snapshot={value} />…</button>
      </div>}
      {moduleName !== undefined && <>
        <label className="dialog-field">Module Name
          <input value={moduleName} readOnly={properties.module_name_editable === false} aria-describedby={moduleHint}
            onChange={event => { setModuleName(event.target.value); setError(""); }} />
        </label>
        <small id={moduleHint}>{properties.module_name_editable === false
          ? "This PCB footprint is read-only here. Use Tools → PCB Tools → Footprint Name Editor to check the pad mapping."
          : "Enter the PCB footprint only, for example R_0805. The component name in parentheses is preserved automatically."}</small>
      </>}
      {bomParameters && <details className="dialog-options bom-parameters">
        <summary tabIndex={0}>Bill of Materials</summary>
        {bomParameters.map((text, index) => <label key={index} className="dialog-field">
          {headings[index]}
          <input value={text} maxLength={252} onChange={event =>
          {
            const next: typeof bomParameters = [...bomParameters];
            next[index] = event.target.value;
            setBomParameters(next);
            setError("");
          }} />
        </label>)}
      </details>}
    </Dialog>
    {editingDraft && draftUnit && <DraftSourceEditor session={properties.session} value={value} unit={draftUnit}
      helpAvailable={helpAvailable} onHelp={onHelp} onCancel={() => setEditingDraft(false)}
      onAccept={(edited) => { setValue(edited); setEditingDraft(false); setError(""); }} />}
    {editingSignal && signal && <SignalEditorDialog session={properties.session} bias={value} initial={signal}
      unit={properties.part.kind === "IG" ? "A" : "V"} helpAvailable={helpAvailable} onHelp={onHelp}
      onCancel={() => setEditingSignal(false)}
      onAccept={(edited) => { setSignal(edited); setEditingSignal(false); setError(""); }} />}
  </>;
}
