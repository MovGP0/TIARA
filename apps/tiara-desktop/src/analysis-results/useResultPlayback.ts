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
  const columns = Array.from(state.selected, (curve) => curve + 1);
  let first: number | undefined;
  let last: number | undefined;
  if (run.archive)
  {
    const curves = run.archive.plots[plotIndex]?.curves;
    const speaker = curves?.find((curve, index) => curve.speakerAudio !== undefined && state.selected.has(index));
    first = speaker?.points[0]?.[0];
    last = speaker?.points.at(-1)?.[0];
  }
  else
  {
    if (run.domain !== "time" || run.plots || !run.speakerAudio?.curves.some(({ column }) => columns.includes(column))) { return null; }
    first = run.table.rows[0]?.[0];
    last = run.table.rows.at(-1)?.[0];
  }
  if (first === undefined || last === undefined || !Number.isFinite(first) || !Number.isFinite(last)) { return null; }
  // FUN_016d6df0 truncates its FROM and TO positions to milliseconds.
  const start = Math.trunc(Math.max(first, inverse(range[0], state.axes.x)) * 1000) / 1000;
  const end = Math.trunc(Math.min(last, inverse(range[1], state.axes.x)) * 1000) / 1000;
  if (!Number.isFinite(start) || !Number.isFinite(end) || start < 0 || end <= start) { return null; }
  return { pageId: run.id, sampleRevision: run.sampleRevision, plotIndex: run.archive ? plotIndex : undefined, columns, start, end };
}

interface AudioSession
{
  context: AudioContext;
  source?: AudioBufferSourceNode;
  timer?: number;
}

export function useResultPlayback(owner: string | undefined, setError: (message: string) => void)
{
  const session = useRef<AudioSession | null>(null);
  const [display, setDisplay] = useState<{ owner: string; position?: number } | null>(null);
  const release = useCallback(() =>
  {
    const active = session.current;
    session.current = null;
    if (!active) { return; }
    window.clearInterval(active.timer);
    if (active.source)
    {
      active.source.onended = null;
      active.source.disconnect();
    }
    void active.context.close().catch(() => undefined);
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
    let active: AudioSession | undefined;
    try
    {
      const context = new AudioContext();
      active = { context };
      session.current = active;
      setDisplay({ owner });
      const [, bytes] = await Promise.all([
        context.resume(),
        readResultWavAudio(selection.pageId, selection.columns, selection.sampleRevision, selection.plotIndex),
      ]);
      if (session.current !== active) { return; }
      const buffer = await context.decodeAudioData(bytes);
      if (session.current !== active) { return; }
      const end = Math.min(selection.end, buffer.duration);
      if (end <= selection.start) { throw new Error("The visible time range contains no audio samples."); }

      const source = context.createBufferSource();
      active.source = source;
      source.buffer = buffer;
      source.connect(context.destination);
      // FUN_01a88980 ends position updates, erases the playback marker and
      // releases audio. A late completion must leave a newer session alone.
      source.onended = function finishPlayback()
      {
        if (session.current === active) { stop(); }
      };
      const started = context.currentTime;
      source.start(started, selection.start, end - selection.start);
      // FUN_01a88bf0 samples the player in whole milliseconds. All visible
      // plots share this position, so one render replaces every prior marker.
      active.timer = window.setInterval(function updatePlaybackPosition()
      {
        if (session.current !== active) { return; }
        const elapsed = Math.max(0, context.currentTime - started);
        const position = Math.trunc(Math.min(end, selection.start + elapsed) * 1000) / 1000;
        setDisplay({ owner, position });
      }, 200);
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
