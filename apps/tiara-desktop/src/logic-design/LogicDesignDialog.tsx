import { useEffect, useState } from "react";
import { analyzeLogicDesign, openWebsite } from "../bridge";
import { Dialog } from "../shared/Dialog";
import { Results, type View } from "./Results";
import { Rsx } from "../instruments/Rsx";
import type { LogicAnalysis, LogicInput } from "./types";
import "./logic-design.css";

interface Draft extends LogicInput { view: View }

export function newFunction(): Draft
{
  return { variables: 3, expression: "", view: "Truth table" };
}

interface Props
{
  draft: Draft;
  onChange: (draft: Draft) => void;
  busy: boolean;
  onCreate: (input: LogicInput) => Promise<void>;
  onClose: () => void;
}

type DesignCommand =
  | { type: "Variables"; variables: number; view: View }
  | { type: "Expression"; expression: string }
  | { type: "Switch"; view: View }
  | { type: "Majority" };

export function LogicDesignDialog({ draft, onChange, busy, onCreate, onClose }: Props)
{
  const { variables, expression, view } = draft;
  const [result, setResult] = useState<LogicAnalysis>();
  const [error, setError] = useState("");
  const [selected, setSelected] = useState<string>();


  function change(input: Draft)
  {
    setError(""); setSelected(undefined);
    if (input.expression !== expression || input.variables !== variables) { setResult(undefined); }
    onChange(input);
  }

  function dispatch(command: DesignCommand)
  {
    switch (command.type)
    {
      case "Variables": change({ ...draft, variables: command.variables, view: command.view }); break;
      case "Expression": change({ ...draft, expression: command.expression }); break;
      case "Switch": onChange({ ...draft, view: command.view }); break;
      case "Majority": change({ ...draft, variables: 3, expression: "AB + AC + BC" }); break;
    }
  }

  useEffect(() =>
  {
    if (!expression.trim()) { return; }
    let current = true;
    const timer = window.setTimeout(async () =>
    {
      try
      {
        const analysis = await analyzeLogicDesign({ variables, expression });
        if (current) { setResult(analysis); }
      }
      catch (reason) { if (current) { setError(String(reason)); } }
    }, 180);
    return () => { current = false; window.clearTimeout(timer); };
  }, [variables, expression]);

  async function submit()
  {
    if (!result || variables > 5) { return; }
    if (view !== "Schematic") { onChange({ ...draft, view: "Schematic" }); return; }
    setError("");
    try { await onCreate({ variables, expression }); }
    catch (reason) { setError(String(reason)); }
  }

  return <Dialog title="Logic Design" className="logic-design" initialFocus="input" busy={busy} error={error}
    helpAvailable onHelp={() => void openWebsite("logicDesign").catch(reason => setError(String(reason)))}
    onCancel={onClose} cancelLabel="Close" onSubmit={() => void submit()}
    submitLabel={view === "Schematic" ? "Create new draft" : "Preview schematic"} submitDisabled={!result || variables > 5}
    actions={<button type="button" disabled={busy} onClick={event => {
      change(newFunction());
      event.currentTarget.form?.querySelector("input")?.focus();
    }}>New function</button>}>
    <Rsx view="LogicDesignDialog" snapshot={{ ...draft, ready: !!result, failed: !!error }} send={dispatch}
      slots={{ results: result && <Results view={view} result={result} selected={selected} onSelect={setSelected} /> }} />
  </Dialog>;
}
