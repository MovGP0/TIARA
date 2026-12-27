import { useRef, useState } from "react";
import * as bridge from "../bridge";
import { MenuBar } from "../MenuBar";
import { Dialog } from "../shared/Dialog";
import type { Snapshot } from "../types";
import type { AnalysisParameterAction, AnalysisParametersInfo, ParameterRow } from "./types";
import "./analysis-parameters.css";

type Props = { initial: AnalysisParametersInfo } & (
  | { onClose: (snapshot?: Snapshot) => void; onNetlistChange?: never }
  | { onNetlistChange: (request: string, action: AnalysisParameterAction) => Promise<void>; onClose?: never }
);

const viewKey = "tiara.analysisParameters.viewAll";

function readViewPreference()
{
  try { return window.localStorage.getItem(viewKey) === "true"; }
  catch { return false; }
}

function ParameterInput({ row, value, onChange }: { row: ParameterRow; value: string; onChange: (value: string) => void })
{
  const options = row.kind === "boolean" ? [["0", "No"], ["1", "Yes"]]
    : row.kind === "choice" ? [["1", "0"], ["2", "1"], ["3", "2"]] : null;
  if (options)
  {
    return <select value={value} onChange={(event) => onChange(event.target.value)}>
      {!options.some(([code]) => code === value) && <option value={value}>{value}</option>}
      {options.map(([code, label]) => <option key={code} value={code}>{label}</option>)}
    </select>;
  }
  return <input value={value} inputMode={row.kind === "integer" ? "numeric" : "text"}
    onChange={(event) => onChange(event.target.value)} />;
}

export function AnalysisParametersDialog({ initial, onClose, onNetlistChange }: Props)
{
  const [values, setValues] = useState(() => initial.rows.map((row) => row.value));
  const [description, setDescription] = useState(initial.description);
  const [viewAll, setViewAll] = useState(() => !!onNetlistChange || readViewPreference());
  const [reset, setReset] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const running = useRef(false);
  const rows = initial.rows.map((row, index) => ({ row, index, position: viewAll ? row.allPosition : row.mainPosition }))
    .filter(({ position }) => position !== null).sort((left, right) => (left.position ?? 0) - (right.position ?? 0));

  function toggleView()
  {
    const next = !viewAll;
    setViewAll(next);
    try { window.localStorage.setItem(viewKey, String(next)); } catch { /* The current view remains usable. */ }
  }

  function restoreDefaults()
  {
    setNotice("");
    setReset(true);
    setValues(initial.rows.map((row) => row.defaultValue));
    setDescription(initial.defaultDescription);
    setError("");
  }

  async function preset(command: "open" | "save" | "saveAs")
  {
    if (running.current || onNetlistChange) { return; }
    running.current = true;
    setBusy(true);
    setError("");
    try
    {
      const loaded = await bridge.parameterPreset({ session: initial.session, command, values, description, restoreDefaults: reset });
      if (!loaded) { return; }
      setReset(false);
      setValues(loaded.rows.map((row) => row.value));
      setDescription(loaded.description);
      setNotice(command === "open" ? "Preset loaded. Choose OK to apply it to this circuit." : "Preset saved.");
    }
    catch (reason) { setError(String(reason)); }
    finally { running.current = false; setBusy(false); }
  }

  async function finish(action: AnalysisParameterAction)
  {
    if (running.current) { return; }
    running.current = true;
    setBusy(true);
    setError("");
    try
    {
      if (onNetlistChange) { await onNetlistChange(initial.session, action); }
      else { onClose(await bridge.changeAnalysisParameters(initial.session, action)); }
    }
    catch (reason)
    {
      if (action.type === "cancel" && onClose) { onClose(); }
      else { setError(String(reason)); }
    }
    finally { running.current = false; setBusy(false); }
  }

  return <Dialog title={onNetlistChange ? "Set Parameters" : "Analysis Parameters"} busy={busy} error={error}
    onSubmit={() => { void finish({ type: "accept", values, description, restoreDefaults: reset }); }}
    onCancel={() => { void finish({ type: "cancel" }); }}
    helpAvailable={bridge.native} onHelp={() => void bridge.openHelp().catch(reason => setError(String(reason)))}
    actions={<fieldset className="analysis-parameters-menu" disabled={busy}>
      <MenuBar label="Analysis parameter sets" menus={[{ id: "analysisParameterSets", label: "…", items: [
        ...(onNetlistChange ? [] : [{ id: "parameterCommand:viewAll", label: viewAll ? "Main Parameters" : "View All", run: toggleView }]),
        { id: "parameterCommand:tinaDefault", label: "TINA Default", run: restoreDefaults },
        ...(onNetlistChange ? [] : [
          { id: "parameterCommand:open", label: "Open...", run: () => { void preset("open"); } },
          { id: "parameterCommand:save", label: "Save", run: () => { void preset("save"); } },
          { id: "parameterCommand:saveAs", label: "Save As...", run: () => { void preset("saveAs"); } },
        ]),
      ] }]} />
    </fieldset>}>
    {notice && <small role="status">{notice}</small>}
    {onNetlistChange && <small>These are editor settings. Only the first changed SPICE parameter updates an existing
      .OPTIONS or .TRAN line. Simulation supports TEMP, TNOM, GMIN, ABSTOL, VNTOL, RELTOL, PIVREL, PIVTOL, ITL1, ITL2, ITL4, CHGTOL and TRTOL on .OPTIONS.</small>}
    <div className="analysis-parameters-grid">
      {rows.map(({ row, index }) => <label key={row.slot} className="dialog-field">{row.caption}
        <ParameterInput row={row} value={values[index]} onChange={(value) =>
        {
          setValues((current) => current.map((previous, position) => position === index ? value : previous));
          setError("");
        }} />
      </label>)}
    </div>
    <label className="analysis-parameters-description">Description<textarea rows={3} value={description}
      onChange={(event) => setDescription(event.target.value)} /></label>
  </Dialog>;
}
