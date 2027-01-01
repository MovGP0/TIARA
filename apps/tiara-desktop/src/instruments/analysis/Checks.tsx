import { Rsx } from "../Rsx";
import { Histogram, Mask, type Area } from "./accumulate";
import type { Signal } from "./measurements";
import { Entry, formatted, Source } from "./Fields";
import type { Session } from "./session";

interface Props { model: Session; traces: (Signal | undefined)[]; stamp?: number }

export function Distribution({ model, traces, stamp }: Props)
{
  const { area: a, height, histogram: h, update } = model;
  const horizontal = a.direction === "horizontal";
  const label = traces[a.source]?.unit ?? "V";
  const unit = horizontal ? "s" : label;
  const change = (patch: Partial<Area>) => update(() =>
  {
    Object.assign(a, patch);
    if (h) { model.histogram = new Histogram(a); }
  });
  const fmt = (n: number) => formatted(n, unit);
  type HistogramCommand = { type: "DirectionCommand"; direction: Area["direction"] }
    | { type: "BinsCommand"; bins: number } | { type: "HeightCommand"; height: number }
    | { type: "ToggleCommand" | "ResetCommand" };
  function send(command: HistogramCommand)
  {
    switch (command.type)
    {
      case "DirectionCommand": change({ direction: command.direction }); break;
      case "BinsCommand": change({ bins: command.bins }); break;
      case "HeightCommand": update(() => { model.height = command.height; }); break;
      case "ToggleCommand": update(() => { model.histogram = h ? undefined : new Histogram(a); }); break;
      case "ResetCommand": update(() => { model.histogram = new Histogram(a, stamp); }); break;
    }
  }
  return <Rsx view="AnalysisHistogram" snapshot={{
    horizontal, bins: a.bins, height, histogram: h && {
      bars: h.bins.map((n, i) => [h.peak ? 100 * n / h.peak : 0, fmt(h.start + i * h.width) + " · " + n + " hits"]),
      count: h.count, peak: h.peak, width: fmt(h.width), min: fmt(h.min), max: fmt(h.max),
      mean: fmt(h.mean), deviation: fmt(h.deviation),
    },
  }} send={send} slots={{
    source: <Source label="Histogram source" value={a.source} traces={traces} set={source => change({ source })} />,
    left: <Entry label="Left" unit="s" value={a.left} set={left => change({ left })} accept={n => n < a.right} />,
    right: <Entry label="Right" unit="s" value={a.right} set={right => change({ right })} accept={n => n > a.left} />,
    low: <Entry label="Bottom" unit={label} value={a.low} set={low => change({ low })} accept={n => n < a.high} />,
    high: <Entry label="Top" unit={label} value={a.high} set={high => change({ high })} accept={n => n > a.low} />,
  }} />;
}

export function MaskTest({ model, traces, stamp }: Props)
{
  const { mask, maskSource, update, seconds, margin } = model;
  const signal = traces[maskSource];
  function clear(change: () => void)
  {
    update(() => { model.mask = undefined; model.showFailure = false; change(); });
  }
  type MaskCommand = { type: "BuildCommand" | "RunCommand" | "StopCommand" | "FailureCommand" | "ResetCommand" | "RemoveCommand" };
  function send(command: MaskCommand)
  {
    update(() =>
    {
      if (command.type === "BuildCommand" && signal && stamp !== undefined)
      {
        model.mask = new Mask(maskSource, signal, seconds, margin, stamp);
        model.showFailure = false;
        return;
      }
      if (!mask) { return; }
      switch (command.type)
      {
        case "RunCommand": mask.running = !mask.running; break;
        case "StopCommand": model.stop = !model.stop; break;
        case "FailureCommand": model.showFailure = !model.showFailure; break;
        case "ResetCommand": model.showFailure = false; mask.reset(stamp ?? NaN); break;
        case "RemoveCommand": model.mask = undefined; model.showFailure = false; break;
      }
    });
  }
  return <Rsx view="AnalysisMask" snapshot={{
    build: !!signal && stamp !== undefined && !mask?.running, stop: model.stop, showFailure: model.showFailure,
    mask: mask && { running: mask.running, failure: !!mask.failure, passed: mask.passed, failed: mask.failed,
      result: mask.lastResult ?? "Waiting for next trace" },
  }} send={send} slots={{
    source: <Source label="Mask source" traces={traces} value={maskSource} set={i => clear(() => { model.maskSource = i; })} />,
    time: <Entry label="Time tolerance" value={seconds} unit="s" set={v => clear(() => { model.seconds = v; })} accept={v => v >= 0} />,
    level: <Entry label="Level tolerance" value={margin} unit={signal?.unit ?? "V"}
      set={v => clear(() => { model.margin = v; })} accept={v => v >= 0} />,
  }} />;
}
