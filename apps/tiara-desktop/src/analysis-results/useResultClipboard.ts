import { useLayoutEffect, useRef, useState } from "react";
import type { RefObject } from "react";
import type { AnalysisRun, AnalysisPlot } from "../analysis";
import * as bridge from "../bridge";
import { clipboardArtwork } from "./clipboardArtwork";
import { shiftedPlot } from "./resultPlot";
import { editableCurves, phasorValues, selectionPlots, selectionText } from "./clipboardData";
import type { ComparisonCurve } from "./clipboardData";
import { phasorClipboardImage } from "./phasorImage";
import type { PlotState, ResultSession } from "./resultPlot";

// The OS owns the clipboard. Retain one typed selection only for comparison
// inside this application, and check its native identity again at paste time.
let clipboard: { token: string; curves: ComparisonCurve[] } | undefined;

interface Options
{
  dialog: RefObject<HTMLDialogElement | null>;
  session: ResultSession; run: AnalysisRun | null; pageName: string;
  plots: AnalysisPlot[]; states: Record<number, PlotState>; plotIndex: number; rowIndex: number;
  mode: "Curves" | "Table"; busy: boolean;
  setError: (message: string) => void;
}

export function useResultClipboard({ dialog, session, run, pageName, plots, states, plotIndex, rowIndex, mode, busy, setError }: Options)
{
  const owner = useRef(0);
  const pending = useRef(false);
  const [working, setWorking] = useState(false);
  const [message, setMessage] = useState("");
  useLayoutEffect(() =>
  {
    setMessage("");
    return () => { owner.current++; };
  }, [session, run?.id, run?.sampleRevision, pageName, plotIndex, rowIndex, mode, busy]);
  const plot = plots[plotIndex];
  const available = !!run?.id && !busy && !working;
  const canCopy = available && (run?.phasorDiagram ? mode === "Curves" : !!states[plotIndex]?.selected.size);
  const canCopyAll = available && (!!run?.phasorDiagram || plots.some(p => (p.digital ?? p.curves).length));
  const canPaste = available && mode === "Curves" && !!plot && !plot.digital && !plot.harmonicStems && !plot.smith && !!clipboard?.curves.length;

  async function perform(task: (current: () => boolean) => Promise<string>)
  {
    if (pending.current || !dialog.current?.open || dialog.current.querySelector("dialog[open]")) { return; }
    const version = owner.current;
    const current = () => version === owner.current && !!dialog.current?.open;
    pending.current = true;
    setWorking(true); setMessage(""); setError("");
    try
    {
      const status = await task(current);
      if (current()) { setMessage(status); }
    }
    catch (reason) { if (current()) { setError(String(reason)); } }
    finally { pending.current = false; setWorking(false); }
  }

  function copy(all = false)
  {
    if (!run?.id || !(all ? canCopyAll : canCopy)) { return; }
    const id = run.id;
    return perform(async current =>
    {
      if (run.phasorDiagram && mode === "Curves")
      {
        const diagram = dialog.current?.querySelector<SVGSVGElement>("svg.phasor-diagram");
        if (!diagram) { throw new Error("The phasor diagram is unavailable."); }
        const image = await phasorClipboardImage(diagram);
        if (!current()) { return ""; }
        await bridge.copyResultImage(image);
        clipboard = undefined;
      }
      else
      {
        const entries = selectionPlots(run, plots, states, session, plotIndex, all);
        const text = run.phasorDiagram ? phasorValues(run, session) : selectionText(pageName, entries);
        const image = mode === "Curves" ? await clipboardArtwork(entries.map(entry => ({ ...entry, plot: shiftedPlot(entry.plot, entry.state) }))) : undefined;
        if (!current()) { return ""; }
        const token = await bridge.copyResultSelection(id, pageName, run.sampleRevision, text, image);
        clipboard = { token, curves: editableCurves(entries) };
      }
      return mode === "Curves" ? "Diagram copied to clipboard." : "Values copied to clipboard.";
    });
  }

  function paste()
  {
    const source = clipboard;
    if (!canPaste || !source || !run) { return; }
    return perform(async current =>
    {
      const matches = await bridge.resultClipboardMatches(source.token);
      if (!current()) { return ""; }
      if (!matches || source !== clipboard) { throw new Error("The clipboard changed. Copy the curves again before pasting."); }
      session.compare(plotIndex, rowIndex, plot, run, source.curves);
      return "Curves pasted for comparison.";
    });
  }

  return { canCopy, canCopyAll, canPaste, copy, paste, working, message };
}
