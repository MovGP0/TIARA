import { useLayoutEffect, useRef } from "react";
import type { RefObject } from "react";
import { validateResultPrint } from "../bridge";
import type { AnalysisRun } from "../analysis";
import type { ResultSession } from "./resultPlot";

/** Print the existing chart, preserving the active view and its SVG clip paths.
 * A late validation cannot authorise the next diagram, table or page. */
export function useResultPrint(
  ref: RefObject<HTMLDialogElement | null>, session: ResultSession, run: AnalysisRun | null, name: string,
  diagram: number, mode: "Curves" | "Table", busy: boolean, setError: (message: string) => void,
)
{
  const checking = useRef<symbol | null>(null);
  useLayoutEffect(() => () => { checking.current = null; }, [session, run?.id, run?.sampleRevision, name, diagram, mode, busy]);

  async function print()
  {
    const dialog = ref.current;
    if (!run?.id || !dialog?.open || busy || checking.current || dialog.querySelector("dialog[open]")) { return; }
    const content = dialog.querySelector(".results-window-content");
    const target = content?.querySelector(mode === "Table" ? "tbody tr" : "svg[data-result-canvas]");
    if (!content || !target) { setError("There is no chart or table data to print in this view."); return; }

    // React can reuse the SVG node when an edit changes its printed contents.
    const presentation = session.getPresentationSnapshot()[diagram];
    const comparison = session.getComparisons()[diagram];
    const annotations = session.getText()[diagram];
    const phasor = session.getPhasor();
    const token = Symbol();
    checking.current = token;
    setError("");
    try
    {
      await validateResultPrint(run.id, name, run.sampleRevision);
      if (checking.current !== token || !dialog.open || dialog.querySelector("dialog[open]")) { return; }
      const changed = mode === "Curves" && (presentation !== session.getPresentationSnapshot()[diagram]
        || comparison !== session.getComparisons()[diagram] || annotations !== session.getText()[diagram]
        || phasor !== session.getPhasor());
      if (changed || !content.contains(target)) { throw new Error("The displayed data changed. Review it before printing."); }
      const error = content.querySelector("[data-equation-error]")?.getAttribute("data-equation-error");
      if (error) { throw new Error(error); }
      if (content.querySelector('[data-equation-text][visibility="hidden"]'))
      {
        throw new Error("Wait for diagram text to finish loading before printing.");
      }
      window.print();
    }
    catch (reason) { if (checking.current === token) { setError(String(reason)); } }
    finally { if (checking.current === token) { checking.current = null; } }
  }
  return print;
}
