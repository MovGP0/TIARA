import { useRef, useState } from "react";
import { Dialog } from "../shared/Dialog";
import { listControls, modeChoices } from "./domain";
import type { AnalysisModeAction, AnalysisModeInfo, ListCommand, ModeSettings } from "./types";
import "./analysis-mode.css";

interface Props
{
  initial: AnalysisModeInfo;
  onAction: (action: AnalysisModeAction) => Promise<AnalysisModeInfo | null>;
  onHelp: (session: string, revision: number) => Promise<void>;
  onClose: () => void;
}

export function AnalysisModeDialog({ initial, onAction, onHelp, onClose }: Props)
{
  const [info, setInfo] = useState(initial);
  const [settings, setSettings] = useState(initial.settings);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const running = useRef(false);
  async function run(action: AnalysisModeAction)
  {
    if (running.current)
    {
      return;
    }
    running.current = true; setBusy(true); setError("");
    try
    {
      const reply = await onAction(action);
      if (reply)
      {
        setInfo(reply);
        if (action.type === "list" && action.command === "accept" && !reply.list)
        {
          setSettings((current) => ({ ...current, temperatureCases: reply.settings.temperatureCases }));
        }
      }
      else
      {
        onClose();
      }
    }
    catch (reason)
    {
      setError(String(reason));
    }
    finally
    {
      running.current = false; setBusy(false);
    }
  }
  async function help()
  {
    if (running.current)
    {
      return;
    }
    running.current = true; setBusy(true); setError("");
    try
    {
      await onHelp(info.session, info.revision);
    }
    catch (reason)
    {
      setError(String(reason));
    }
    finally
    {
      running.current = false; setBusy(false);
    }
  }
  const owner = { session: info.session, revision: info.revision };
  function field(key: keyof ModeSettings, caption: string, disabled = false)
  {
    return <label>{caption}<input value={String(settings[key])} disabled={disabled}
      onChange={(event) => setSettings({ ...settings, [key]: event.target.value })} /></label>;
  }
  function check(key: keyof ModeSettings, caption: string)
  {
    return <label className="mode-check"><input type="checkbox" checked={settings[key] === true}
      onChange={(event) => setSettings({ ...settings, [key]: event.target.checked })} />{caption}</label>;
  }
  return <>
    <Dialog title="Analysis Mode Selection" className="analysis-mode-dialog" busy={busy || !!info.list}
      error={info.list ? "" : error} initialFocus='input[type="radio"]:checked'
      onSubmit={() => void run({ type: "accept", ...owner, settings })}
      onCancel={() => void run({ type: "cancel", ...owner })} helpAvailable={info.helpAvailable}
      onHelp={() => void help()}>
      <fieldset><legend>Current Mode</legend><div className="mode-choices">
        {modeChoices.map((choice) => <label key={choice.value}><input type="radio" name="analysis-current-mode"
          checked={settings.mode === choice.value} onChange={() => setSettings({ ...settings, mode: choice.value })} />{choice.label}</label>)}
      </div></fieldset>
      {settings.mode === "temperatureStepping" && <fieldset><legend>Temperature stepping</legend>
        {field("temperatureStart", "Start temperature")}{field("temperatureEnd", "End temperature")}{field("temperatureCases", "Number of cases")}
        {check("temperatureSeparateViews", "Separate cases in diagram")}
        <fieldset><legend>Sweep type</legend>{(["linear", "logarithmic", "list"] as const).map((value) => <label key={value} className="mode-check">
          <input type="radio" name="temperature-sweep" checked={settings.sweepType === value}
            onChange={() => setSettings({ ...settings, sweepType: value })} />{value[0].toUpperCase() + value.slice(1)}</label>)}
        <button type="button" disabled={busy || settings.sweepType !== "list"}
          onClick={() => void run({ type: "listOpen", ...owner, settings })}>Set List…</button></fieldset>
      </fieldset>}
      {settings.mode === "parameterStepping" && <fieldset><legend>Parameter stepping</legend>
        {(["combinational", "parallel"] as const).map((value) => <label key={value} className="mode-check"><input type="radio" name="parameter-stepping"
          checked={settings.stepping === value} onChange={() => setSettings({ ...settings, stepping: value })} />{value === "combinational" ? "Combinational stepping" : "Parallel stepping"}</label>)}
        {check("parameterSeparateViews", "Separate cases in diagram")}
      </fieldset>}
      {settings.mode === "worstCase" && <fieldset><legend>Worst Case</legend>
        {field("worstCaseCases", "Number of cases", settings.worstCaseMethod !== "stochastic")}
        {check("worstCaseDrawNominal", "Draw nominal value")}
        <fieldset><legend>Method</legend>{(["stochastic", "analytic"] as const).map((value) => <label key={value} className="mode-check"><input type="radio" name="worst-case-method"
          checked={settings.worstCaseMethod === value} onChange={() => setSettings({ ...settings, worstCaseMethod: value })} />{value === "stochastic" ? "Stochastic" : "Analytic"}</label>)}</fieldset>
      </fieldset>}
      {settings.mode === "monteCarlo" && <fieldset><legend>Monte Carlo</legend>
        {field("monteCarloPopulation", "Percent of population")}{field("monteCarloCases", "Number of cases")}
        {check("monteCarloDrawNominal", "Draw nominal values")}
      </fieldset>}
      <p className="dialog-hint">{info.runtimeNotice}</p>
    </Dialog>
    {info.list && <TemperatureList key={`${info.session}-list`} initial={info.list} busy={busy} error={error}
      onAction={(command, edits) => void run({ type: "list", ...owner, command, edits })} />}
  </>;
}

function TemperatureList({ initial, busy, error, onAction }: { initial: string[]; busy: boolean; error: string; onAction: (command: ListCommand, edits: string[]) => void })
{
  const [edits, setEdits] = useState(initial);
  const lastInitial = useRef(initial);
  if (lastInitial.current !== initial)
  {
    lastInitial.current = initial;
    setEdits(initial);
  }
  const controls = listControls(edits.length);
  return <Dialog title="Temperature step list" className="temperature-step-list" busy={busy} error={error}
    showHelp={false} helpAvailable={false} onSubmit={() => onAction("accept", edits)} onCancel={() => onAction("cancel", edits)}
    actions={<><button type="button" disabled={busy || !controls.canAdd} onClick={() => onAction("add", edits)}>Add New</button>
      <button type="button" disabled={busy || !controls.canRemove} onClick={() => onAction("remove", edits)}>Remove Last</button>
      <button type="button" disabled={busy} onClick={() => onAction("clear", edits)}>Clear</button></>}>
    <div className="temperature-list-rows">{edits.map((value, index) => <label key={index}>Temperature #{index + 1}<input value={value}
      onChange={(event) => setEdits(edits.map((current, row) => row === index ? event.target.value : current))} /></label>)}</div>
    {!controls.canClose && <p className="dialog-hint">Add at least two rows before closing this list.</p>}
  </Dialog>;
}
