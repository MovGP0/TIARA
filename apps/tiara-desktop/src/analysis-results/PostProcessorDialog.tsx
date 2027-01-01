import { useState } from "react";
import type { AnalysisRun, AnalysisStatus } from "../analysis";
import { processResultCurves, type CurveDefinition } from "../bridge";
import { handleHelpKey, trapFocus, useModal } from "../shared/modal";
import { Rsx } from "../instruments/Rsx";
import { RunResults } from "./RunResults";
import { acInputs, acPreview, type Signal } from "./acPostProcessor";
import "./post-processor.css";

export function evaluationLimit(run: AnalysisRun)
{
  if (run.postProcessor?.trajectory)
  {
    return run.domain === "frequency" ? "Edit this AC function on its original analysis page." : "Edit this XY plot on its original analysis page.";
  }
  if (run.engine === "Common Simulation Data") { return "Imported CSD data has no circuit project. Run an analysis to create project functions."; }
  if (run.domain === "frequency" && !run.archive && !run.phasorDiagram)
  {
    return run.postProcessor?.acSignals?.length ? undefined : "Run an AC transfer analysis to evaluate complex signals.";
  }
  if (run.archive || run.plots || run.phasorDiagram || run.engine === "Built-in logic solver" || !["time", "sweep"].includes(run.domain ?? ""))
  {
    return "Use a transient, DC sweep or AC transfer result. Digital and archived curves cannot be evaluated.";
  }
  return undefined;
}

interface Props
{
  mode: "add" | "evaluate"; run: AnalysisRun; pageName: string; plot: number; labels: Signal[];
  helpAvailable: boolean; onHelp: () => Promise<void>; onCancel: () => void;
  onApply: (status: AnalysisStatus, indexes: number[], change: "insert" | "replace" | "show") => void;
}

type ProcessorCommand =
  | { type: "cancel" | "help" | "clear" }
  | { type: "focus"; horizontal: boolean; caret?: number; focus: boolean }
  | { type: "process"; action: "apply" | "create" | "preview"; selected: number[];
      definitions: CurveDefinition[]; edit?: string; remove?: string; change: "insert" | "replace" | "show" };

export function PostProcessorDialog({ mode, run, pageName, plot, labels, helpAvailable, onHelp, onCancel, onApply }: Props)
{
  const dialog = useModal();
  // Native commands must refer to the page and original trace indexes at open.
  const [source] = useState(() => {
    const project = run.postProcessor;
    return {
      page: { id: run.id!, name: pageName, sampleRevision: run.sampleRevision, plot },
      project, count: labels.length,
      signals: project?.acSignals ? acInputs(labels, project.acSignals, project.definitions) : labels,
    };
  });
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [preview, setPreview] = useState<AnalysisRun>();
  const [created, setCreated] = useState(0);
  const stale = source.page.id !== run.id || source.page.name !== pageName || source.page.plot !== plot
    || source.page.sampleRevision !== run.sampleRevision
    || (source.project !== run.postProcessor && JSON.stringify(source.project) !== JSON.stringify(run.postProcessor));
  const help = () => void onHelp().catch(reason => setError(String(reason)));

  async function dispatch(command: ProcessorCommand)
  {
    switch (command.type) {
      case "cancel": return onCancel();
      case "help": return help();
      case "clear": setPreview(undefined); setError(""); return;
      case "focus":
        requestAnimationFrame(() => {
          const field = dialog.current?.querySelector<HTMLInputElement>(command.horizontal ? "[data-horizontal]" : "[data-expression]");
          if (command.focus) { field?.focus(); }
          if (command.caret != null) { field?.setSelectionRange(command.caret, command.caret); }
        });
        return;
      case "process": {
        if (stale || busy) { return; }
        const { selected, definitions, edit, remove, action, change } = command;
        setBusy(true); setError(""); setPreview(undefined);
        try {
          const result = await processResultCurves({ ...source.page, selected, definitions, edit, remove, preview: action !== "apply" });
          if (result.type === "applied") { onApply(result.status, selected, change); }
          else if (action === "create") { setCreated(value => value + 1); }
          else {
            const { name, xExpression } = definitions[0];
            setPreview(source.project?.acSignals ? acPreview(run, name, result) : {
              title: "Preview", engine: run.engine, summary: "", domain: "sweep",
              table: { columns: [xExpression ?? run.table.columns[0], name], rows: result.points },
            });
          }
        } catch (reason) { setError(String(reason)); }
        finally { setBusy(false); }
      }
    }
  }

  return <dialog ref={dialog} className="workbench-dialog post-processor" aria-label="Post-processor"
    aria-busy={busy} aria-modal="true" tabIndex={-1}
    onCancel={event => { event.preventDefault(); if (!busy) { onCancel(); } }}
    onKeyDown={event => {
      event.stopPropagation();
      trapFocus(event, event.currentTarget);
      handleHelpKey(event, !busy && helpAvailable ? help : undefined);
      if (event.key === "F5" || ((event.ctrlKey || event.metaKey) && ["n", "o", "s"].includes(event.key.toLowerCase()))) {
        event.preventDefault();
      }
    }}>
    <Rsx view="PostProcessorDialog" snapshot={{
      mode, count: source.count, signals: source.signals, project: source.project, transient: run.domain === "time",
      unavailable: evaluationLimit(run), stale, busy, error, created, helpAvailable,
    }} send={dispatch} slots={{ preview: preview && <RunResults run={preview} mode="Curves" /> }} />
  </dialog>;
}
