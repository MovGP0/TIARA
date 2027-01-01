import { ResultPlayback, playback_selection } from "../wasm.ts";
import { useCallback, useEffect, useRef, useState } from "react";
import type { AnalysisRun } from "../analysis";
import { readResultWavAudio } from "../bridge";
import { inverse } from "./axes";
import type { PlotState, Range } from "./resultPlot";

interface PlaybackSelection
{
  pageId: string;
  sampleRevision?: string;
  plotIndex?: number;
  columns: number[];
  start: number;
  end: number;
}

export function playbackSelection(run: AnalysisRun | null, plotIndex: number, state: PlotState | null, range: Range | null): PlaybackSelection | null
{
  if (!run?.id || !state || !range) { return null; }
  return playback_selection(run, plotIndex, [...state.selected], inverse(range[0], state.axes.x), inverse(range[1], state.axes.x));
}

export function useResultPlayback(owner: string | undefined, setError: (message: string) => void)
{
  const session = useRef<ResultPlayback | null>(null);
  const [display, setDisplay] = useState<{ owner: string; position?: number } | null>(null);
  const release = useCallback(() =>
  {
    const active = session.current;
    session.current = null;
    active?.close();
  }, []);

  useEffect(() =>
  {
    setDisplay(null);
    return release;
  }, [owner, release]);

  function stop()
  {
    release();
    setDisplay(null);
  }

  async function toggle(selection: PlaybackSelection | null)
  {
    if (session.current) { stop(); return; }
    if (!owner || !selection) { return; }
    setError("");
    let active: ResultPlayback | undefined;
    try
    {
      const player = new ResultPlayback(selection.start, selection.end);
      session.current = active = player;
      setDisplay({ owner });
      await player.play(
        () => readResultWavAudio(selection.pageId, selection.columns, selection.sampleRevision, selection.plotIndex),
        () => { if (session.current === player) stop(); },
        () => { if (session.current === player) setDisplay({ owner, position: player.position() }); },
      );
    }
    catch (why)
    {
      if (active && session.current !== active) { return; }
      stop();
      setError(`Cannot play result audio. ${String(why)}`);
    }
  }

  const current = display?.owner === owner ? display : null;
  return { active: current !== null, position: current?.position, toggle };
}
