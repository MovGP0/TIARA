import { useRef, useState } from "react";
import { Dialog } from "../shared/Dialog";
import type { Folder, LibraryAction } from "./types";
import type { AdvancedInfo, AnalysisOptionsAction, AnalysisOptionsInfo, AnalysisOptionsReply, Choice, DelayMode, ErcFlags, IntegrationMethod, NonlinearSolver, OptionsMessage, OptionsPage } from "./types";
import "./analysis-options.css";

interface Props
{
  initial: AnalysisOptionsInfo;
  onAction: (action: AnalysisOptionsAction) => Promise<AnalysisOptionsReply>;
  onFolder: (session: string, folder: Folder) => Promise<AnalysisOptionsReply>;
  onHelp: (session: string) => Promise<void>;
  onClose: () => void;
}

function OptionsSelect<T extends string>({ label, value, choices, onChange }: { label: string; value: T | null; choices: Choice<T>[]; onChange: (value: T) => void })
{
  return <label>{label}<select value={value ?? ""} onChange={(event) => onChange(event.target.value as T)}>
    {value === null && <option value="" disabled>Unavailable</option>}
    {choices.map((choice) => <option key={choice.value} value={choice.value}>{choice.label}</option>)}
  </select></label>;
}

export function AnalysisOptionsDialog({ initial, onAction, onFolder, onHelp, onClose }: Props)
{
  const [info, setInfo] = useState(initial);
  const [glitch, setGlitch] = useState(initial.glitchControlText);
  const [precision, setPrecision] = useState(String(initial.options.numericPrecision));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const running = useRef(false);
  async function run(request: () => Promise<AnalysisOptionsReply>, closeOnFailure = false)
  {
    if (running.current) { return; }
    running.current = true; setBusy(true); setError("");
    try
    {
      const reply = await request();
      if (reply.info) { setInfo(reply.info); }
      else { onClose(); }
    }
    catch (reason)
    {
      if (closeOnFailure) { onClose(); }
      else { setError(String(reason)); }
    }
    finally { running.current = false; setBusy(false); }
  }
  function send(action: AnalysisOptionsAction)
  {
    return run(() => onAction(action), action.type === "cancel" || action.type === "advancedCancel");
  }
  function change(message: OptionsMessage) { void send({ type: "change", session: info.session, message }); }
  function ercFlag(key: keyof ErcFlags, value: boolean)
  {
    const flags = info.options.erc;
    change({ type: "ercOptionsChanged", value: { applyRules: flags.applyRules, warnUnconnectedPins: flags.warnUnconnectedPins,
      checkUnconnectedWires: flags.checkUnconnectedWires, [key]: value } });
  }
  async function help(session: string)
  {
    try { await onHelp(session); }
    catch (reason) { setError(String(reason)); }
  }
  return <>
    <Dialog title="Analysis Options" className="analysis-options-dialog" busy={busy} error={error || info.error || ""}
      helpAvailable={info.helpAvailable} onHelp={() => void help(info.session)}
      onSubmit={() => void send({ type: "accept", session: info.session, glitch, precision: Number(precision) })}
      onCancel={() => void send({ type: "cancel", session: info.session })}
      actions={<button type="button" disabled={busy} onClick={() => void send({ type: "advancedOpen", session: info.session })}>Advanced…</button>}>
      <OptionsSelect<OptionsPage> label="Options page" value={info.page} choices={info.pages} onChange={(value) => change({ type: "pageChanged", value })} />
      <div className="analysis-option-groups">
        <fieldset><legend>Analog simulation</legend>
          <OptionsSelect<IntegrationMethod> label="Integration method" value={info.integrationMethod} choices={info.integrationMethods} onChange={(value) => change({ type: "integrationMethodChanged", value })} />
          <label>Integration order<select value={info.integrationOrder ?? ""} onChange={(event) => change({ type: "integrationOrderChanged", value: Number(event.target.value) })}>
            {info.integrationOrders.map((order) => <option key={order} value={order}>{order}</option>)}
          </select></label>
          <OptionsSelect<NonlinearSolver> label="Nonlinear solver" value={info.nonlinearSolver} choices={info.nonlinearSolvers} onChange={(value) => change({ type: "nonlinearSolverChanged", value })} />
          <output className="dialog-hint">PWL controls {info.nonlinearPwlEnabled ? "enabled" : "disabled"}</output>
        </fieldset>
        <fieldset><legend>Digital simulation</legend>
          <OptionsSelect<DelayMode> label="Delay mode" value={info.delayMode} choices={info.delayModes} onChange={(value) => change({ type: "delayModeChanged", value })} />
          <label className="analysis-option-check"><input type="checkbox" disabled={!info.glitchToggleEnabled} checked={info.options.digital.glitchControlEnabled}
            onChange={(event) => change({ type: "glitchControlToggled", value: event.target.checked })} />Enable glitch control</label>
          <label>Glitch control [%]<input aria-label="Glitch control" disabled={!info.glitchEditorEnabled} value={glitch} onChange={(event) => setGlitch(event.target.value)} /></label>
          <label className="analysis-option-check"><input type="checkbox" checked={info.options.digital.generateSynthesizableCode ?? false}
            onChange={event => change({ type: "synthesisToggled", value: event.target.checked })} />Generate synthesizable code</label>
          <label className="analysis-option-check"><input type="checkbox" checked={info.options.digital.oldDigitalEngine ?? false}
            aria-describedby="legacy-digital-timing-hint"
            onChange={event => change({ type: "oldDigitalEngineToggled", value: event.target.checked })} />Use legacy digital timing rules</label>
          <small className="dialog-hint" id="legacy-digital-timing-hint">
            Run Last Simulation reopens Digital Timing Analysis only in legacy mode. This mode rejects incompatible devices.
          </small>
        </fieldset>
        <fieldset><legend>Performance</legend>
          <label className="analysis-option-check"><input type="checkbox" checked={info.options.performance.acceleration} onChange={(event) => change({ type: "accelerationToggled", value: event.target.checked })} />Acceleration</label>
          {info.threadChoices && <>
            <label>Number of threads<select disabled={!info.accelerationControlsEnabled} value={info.options.performance.maximumThreads}
              onChange={(event) => change({ type: "maximumThreadsChanged", value: Number(event.target.value) })}>
              {info.threadChoices.map(({ value, label }) => <option key={value} value={value}>{label}</option>)}
            </select></label>
            <small className="dialog-hint">{info.accelerationControlsEnabled
              ? "Max uses all available CPUs. Dynamic adjusts to system load."
              : "Acceleration is off. Sweeps use one thread and matrix compilation is paused."}</small>
          </>}
          <label className="analysis-option-check"><input type="checkbox" disabled={!info.accelerationControlsEnabled}
            checked={info.options.performance.matrixCompilation ?? true} aria-describedby="matrix-compilation-hint"
            onChange={(event) => change({ type: "matrixCompilationToggled", value: event.target.checked })} />Matrix compilation</label>
          <small className="dialog-hint" id="matrix-compilation-hint">
            Applies to supported built-in TIARA Spice matrix solves. External simulators and digital, symbolic and specialized solvers ignore this setting.
          </small>
        </fieldset>
        <fieldset><legend>Miscellaneous</legend>
          <label>Numeric precision<input type="number" min={0} max={255} step={1} required value={precision}
            onChange={(event) => setPrecision(event.target.value)} /></label>
        </fieldset>
      </div>
      <fieldset className="analysis-erc"><legend>ERC</legend>
        <div className="analysis-erc-switches">
          <label><input type="checkbox" checked={info.options.erc.applyRules} onChange={(event) => ercFlag("applyRules", event.target.checked)} />Apply pin compatibility rules</label>
          <label><input type="checkbox" checked={info.options.erc.warnUnconnectedPins} onChange={(event) => ercFlag("warnUnconnectedPins", event.target.checked)} />Warn about unconnected pins</label>
          <label><input type="checkbox" checked={info.options.erc.checkUnconnectedWires} onChange={(event) => ercFlag("checkUnconnectedWires", event.target.checked)} />Check unconnected wires</label>
        </div>
        <div className="analysis-erc-scroll"><table aria-label="ERC pin compatibility matrix"><thead><tr><th scope="col">Pin type</th>{info.ercColumns.map((label) => <th key={label} scope="col">{label}</th>)}</tr></thead>
          <tbody>{info.ercGrid.map((cells, row) => <tr key={row}><th scope="row">{info.ercRows[row]}</th>{cells.map((marker, column) => <td key={column} className={marker === "W" ? "erc-warning" : marker === "E" ? "erc-error" : ""}>
            {row < column ? <span aria-label="Symmetric duplicate">.</span> : <button type="button" aria-label={`${info.ercRows[row]} / ${info.ercColumns[column]}: ${marker === "W" ? "warning" : marker === "E" ? "error" : "permitted"}`}
              title="Double-click or press Space to cycle permitted, warning and error"
              onDoubleClick={() => change({ type: "ercCellDoubleClicked", value: { row, column } })}
              onKeyDown={(event) => { if (event.key === " ") { event.preventDefault(); change({ type: "ercKeyPressed", value: { row, column, key: " " } }); } }}>{marker.trim() || " "}</button>}
          </td>)}</tr>)}</tbody></table></div>
        <button type="button" onClick={() => change({ type: "resetErcDefaults" })}>Reset Defaults</button>
      </fieldset>
      <p className="dialog-hint">{info.runtimeNotice}</p>
    </Dialog>
    {info.advanced && <AdvancedOptionsDialog key={info.advanced.session} info={info.advanced} busy={busy} helpAvailable={info.helpAvailable} error={error}
      onSend={send} onFolder={(session, folder) => void run(() => onFolder(session, folder))} onHelp={() => void help(info.advanced!.session)} />}
  </>;
}

function AdvancedOptionsDialog({ info, busy, helpAvailable, error, onSend, onFolder, onHelp }: { info: AdvancedInfo; busy: boolean; helpAvailable: boolean; error: string; onSend: (action: AnalysisOptionsAction) => Promise<void>; onFolder: (session: string, folder: Folder) => void; onHelp: () => void })
{
  const [libraries, setLibraries] = useState(info.options.librarySearchList);
  const [subdivision, setSubdivision] = useState(info.subdivision);
  const manager = info.manager;
  function manage(action: LibraryAction)
  {
    if (!manager) { return; }
    if (action.type === "accept") { setLibraries(manager.paths.join(";")); }
    void onSend({ type: "library", session: manager.session, action });
  }
  return <><Dialog title="Advanced Options" className="advanced-options-dialog" busy={busy} error={error || info.error || ""}
    helpAvailable={helpAvailable} onHelp={onHelp} onSubmit={() => void onSend({ type: "advancedAccept", session: info.session, libraries, subdivision })}
    onCancel={() => void onSend({ type: "advancedCancel", session: info.session })}>
    <label>Library search list<span className="analysis-toolchain-folder">
      <input aria-label="Library search list" value={libraries} onChange={(event) => setLibraries(event.target.value)} />
      <button type="button" onClick={() => void onSend({ type: "manageLibraries", session: info.session, libraries })}>Manage Libraries…</button>
    </span></label>
    <label className="analysis-option-check"><input type="checkbox" checked={info.options.rollbackEnabled} onChange={(event) => void onSend({ type: "advancedChange", session: info.session, message: { type: "rollbackToggled", value: event.target.checked } })} />Enable rollback</label>
    <label>Subdivision<input value={subdivision} onChange={(event) => setSubdivision(event.target.value)} /></label>
    {(["arduino", "atmel"] as const).map((folder, i) =>
    {
      const label = folder === "arduino" ? "Arduino folder" : "Atmel Studio folder";
      return <label key={folder}>{label}<span className="analysis-toolchain-folder">
        <input aria-label={label} readOnly value={folder === "arduino" ? info.options.arduinoPath : info.options.atmelStudioPath} placeholder="Not configured" />
        <button type="button" onClick={() => onFolder(info.session, folder)} aria-label={`Select ${label}`}>Browse…</button>
      </span><small className="dialog-hint">{info.tools[i]}</small></label>;
    })}
    <p className="dialog-hint">Choose OK here and in Analysis Options to save changes. Tool detection checks AVR files without running them. Rollback settings are stored only.</p>
  </Dialog>
  {manager && <Dialog title="HDL Library Manager" className="advanced-options-dialog" busy={busy} error={error || manager.error || ""}
    onSubmit={() => manage({ type: "accept" })} onCancel={() => manage({ type: "cancel" })} helpAvailable={helpAvailable} onHelp={onHelp}>
    <label>VHDL search paths<select size={5} value={manager.selected ?? ""}
      onChange={(event) => manage({ type: "select", index: Number(event.target.value) })}>
      {manager.paths.map((path, index) => <option key={index} value={index}>{path}</option>)}
    </select></label>
    <div className="analysis-toolchain-folder">
      <button type="button" onClick={() => onFolder(manager.session, "library")}>Add folder…</button>
      <button type="button" disabled={manager.selected === null} onClick={() => manage({ type: "remove" })}>Remove path</button>
      <button type="button" disabled={manager.selected === null} onClick={() => manage({ type: "rebuild" })}>Rebuild index</button>
    </div>
    <p className="dialog-hint">Rebuild lists design units in .vhd and .vhdl files in the selected folder. It leaves source files unchanged and does not compile hardware.</p>
    {manager.output.length > 0 && <output className="analysis-hdl-report">{manager.output.join("\n")}</output>}
  </Dialog>}</>;
}
