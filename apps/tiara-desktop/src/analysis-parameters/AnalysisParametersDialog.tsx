import { useRef, useState } from "react";
import * as bridge from "../bridge";
import { MenuBar } from "../MenuBar";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import type { Snapshot } from "../types";
import type { AnalysisParameterAction, AnalysisParametersInfo } from "./types";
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

type ParametersEvent = Omit<Extract<AnalysisParameterAction, { type: "accept" }>, "type">;

function settings(info: AnalysisParametersInfo, restoreDefaults = false): ParametersEvent
{
  return {
    values: info.rows.map(row => restoreDefaults ? row.defaultValue : row.value),
    description: restoreDefaults ? info.defaultDescription : info.description,
    restoreDefaults,
  };
}

export function AnalysisParametersDialog({ initial, onClose, onNetlistChange }: Props)
{
  const [snapshot, setSnapshot] = useState(() => ({ revision: 0, draft: settings(initial) }));
  const draft = useRef(snapshot.draft);
  const [viewAll, setViewAll] = useState(() => !!onNetlistChange || readViewPreference());
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const running = useRef(false);

  function replace(next: ParametersEvent)
  {
    draft.current = next;
    setSnapshot(current => ({ revision: current.revision + 1, draft: next }));
  }

  function toggleView()
  {
    const next = !viewAll;
    setViewAll(next);
    try { window.localStorage.setItem(viewKey, String(next)); } catch { /* The current view remains usable. */ }
  }

  function restoreDefaults()
  {
    setNotice("");
    replace(settings(initial, true));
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
      const loaded = await bridge.parameterPreset({ session: initial.session, command, ...draft.current });
      if (!loaded) { return; }
      replace(settings(loaded));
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
    onSubmit={() => { void finish({ type: "accept", ...draft.current }); }}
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
    <Rsx view="AnalysisParametersDialog" key={snapshot.revision}
      snapshot={{ rows: initial.rows, draft: snapshot.draft, viewAll, netlist: !!onNetlistChange, notice }}
      send={(next: ParametersEvent) => {
        if (next.description === draft.current.description) { setError(""); }
        draft.current = next;
      }} />
  </Dialog>;
}
