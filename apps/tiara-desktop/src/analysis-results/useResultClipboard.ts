import { ResultClipboard } from "../wasm.ts";
import { useLayoutEffect, useState } from "react";
import type { RefObject } from "react";
import type { AnalysisRun, AnalysisPlot } from "../analysis";
import * as bridge from "../bridge";
import { clipboardArtwork } from "./clipboardArtwork";
import { shiftedPlot } from "./resultPlot";
import { editableCurves, phasorValues, selectionPlots, selectionText } from "./clipboardData";
import type { ComparisonCurve } from "./clipboardData";
import { phasorClipboardImage } from "./phasorImage";
import type { PlotState, ResultSession } from "./resultPlot";

interface ClipboardResponse { canCopy: boolean; canCopyAll: boolean; canPaste: boolean }
type ClipboardSource = { token: string; curves: ComparisonCurve[] };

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
  const [owner] = useState(() => new ResultClipboard());
  const [working, setWorking] = useState(false);
  const [message, setMessage] = useState("");
  useLayoutEffect(() =>
  {
    setMessage("");
    return () => owner.invalidate();
  }, [session, run?.id, run?.sampleRevision, pageName, plotIndex, rowIndex, mode, busy]);
  const plot = plots[plotIndex];
  const { canCopy, canCopyAll, canPaste }: ClipboardResponse = owner.options({
    run, busy, mode, plot, plots, selected: states[plotIndex]?.selected.size,
  });

  async function perform(task: (current: () => boolean) => Promise<string>)
  {
    if (!dialog.current?.open || dialog.current.querySelector("dialog[open]")) return;
    const version = owner.begin();
    if (version === undefined) return;
    const current = () => owner.current(version) && !!dialog.current?.open;
    setWorking(true); setMessage(""); setError("");
    try
    {
      const status = await task(current);
      if (current()) { setMessage(status); }
    }
    catch (reason) { if (current()) { setError(String(reason)); } }
    finally { owner.finish(); setWorking(false); }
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
        ResultClipboard.remember(undefined);
      }
      else
      {
        const entries = selectionPlots(run, plots, states, session, plotIndex, all);
        const text = run.phasorDiagram ? phasorValues(run, session) : selectionText(pageName, entries);
        const image = mode === "Curves" ? await clipboardArtwork(entries.map(entry => ({ ...entry, plot: shiftedPlot(entry.plot, entry.state) }))) : undefined;
        if (!current()) { return ""; }
        const token = await bridge.copyResultSelection(id, pageName, run.sampleRevision, text, image);
        ResultClipboard.remember({ token, curves: editableCurves(entries) });
      }
      return mode === "Curves" ? "Diagram copied to clipboard." : "Values copied to clipboard.";
    });
  }

  function paste()
  {
    const source: ClipboardSource | undefined = ResultClipboard.source();
    if (!canPaste || !source || !run) { return; }
    return perform(async current =>
    {
      const matches = await bridge.resultClipboardMatches(source.token);
      if (!current()) { return ""; }
      ResultClipboard.validate(source, matches);
      session.compare(plotIndex, rowIndex, plot, run, source.curves);
      return "Curves pasted for comparison.";
    });
  }

  return { canCopy, canCopyAll, canPaste, copy, paste, working, message };
}
