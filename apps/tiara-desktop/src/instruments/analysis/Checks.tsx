import { PanelKey } from "../controls/PanelControls";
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
  return <>
    <div className="sa-grid">
      <Source label="Histogram source" value={a.source} traces={traces} set={source => change({ source })} />
      <label>Distribution<select value={a.direction} onChange={event => change({ direction: event.target.value as Area["direction"] })}>
        <option value="vertical">Vertical</option><option value="horizontal">Horizontal</option>
      </select></label>
      <Entry label="Left" unit="s" value={a.left} set={left => change({ left })} accept={n => n < a.right} />
      <Entry label="Right" unit="s" value={a.right} set={right => change({ right })} accept={n => n > a.left} />
      <Entry label="Bottom" unit={label} value={a.low} set={low => change({ low })} accept={n => n < a.high} />
      <Entry label="Top" unit={label} value={a.high} set={high => change({ high })} accept={n => n > a.low} />
      <label>Bins<select value={a.bins} onChange={event => change({ bins: Number(event.target.value) })}>
        {[8, 16, 32, 64, 128].map(n => <option key={n}>{n}</option>)}
      </select></label>
      <label>Height<select value={height} onChange={event => update(() => { model.height = Number(event.target.value); })}>
        {[1, 2, 3, 4].map(n => <option key={n} value={n}>{n} div</option>)}
      </select></label>
      <PanelKey pressed={!!h} onPress={() => update(() => { model.histogram = h ? undefined : new Histogram(a); })}>
        Histogram
      </PanelKey>
      <PanelKey disabled={!h} onPress={() => update(() => { model.histogram = new Histogram(a, stamp); })}>Reset histogram</PanelKey>
    </div>
    <small>{horizontal ? "Times of crossings at the band centre." : "Levels of samples in the selected rectangle."}
      {" "}Changing bins or bounds restarts accumulation.</small>
    {h && <div className="sa-result">
      <svg viewBox="0 0 256 100" preserveAspectRatio="none" style={{ height: height * 32 }} role="img" aria-label="Histogram counts">
        {h.bins.map((n, i) =>
        {
          const value = h.peak ? 100 * n / h.peak : 0;
          return <rect key={i} x={i * 256 / a.bins} y={100 - value} width={256 / a.bins - 1} height={value} fill="#64dbca">
            <title>{fmt(h.start + i * h.width)} · {n} hits</title>
          </rect>;
        })}
      </svg>
      <output>{h.count} hits · Peak {h.peak}</output>
      <small>Bin {fmt(h.width)}{h.count > 0 && <><br />Min {fmt(h.min)} · Max {fmt(h.max)}<br />
        Mean {fmt(h.mean)} · σ {fmt(h.deviation)}</>}</small>
    </div>}
  </>;
}

export function MaskTest({ model, traces, stamp }: Props)
{
  const { mask, maskSource, update, seconds, margin } = model;
  const signal = traces[maskSource];
  function clear(change: () => void)
  {
    update(() => { model.mask = undefined; model.showFailure = false; change(); });
  }
  return <>
    <div className="sa-grid">
      <Source label="Mask source" traces={traces} value={maskSource} set={i => clear(() => { model.maskSource = i; })} />
      <Entry label="Time tolerance" value={seconds} unit="s" set={v => clear(() => { model.seconds = v; })} accept={v => v >= 0} />
      <Entry label="Level tolerance" value={margin} unit={signal?.unit ?? "V"} set={v => clear(() => { model.margin = v; })} accept={v => v >= 0} />
      <PanelKey disabled={!signal || stamp === undefined || mask?.running} onPress={() => update(() =>
      {
        if (signal && stamp !== undefined) { model.mask = new Mask(maskSource, signal, seconds, margin, stamp); }
        model.showFailure = false;
      })}>Build mask</PanelKey>
    </div>
    <small>Build from a reference capture. Test each subsequent trace on the same sampling grid.</small>
    {mask && <>
      <div className="sa-grid">
        <PanelKey pressed={mask.running} onPress={() => update(() => { mask.running = !mask.running; })}>
          {mask.running ? "Stop test" : "Start test"}
        </PanelKey>
        <PanelKey pressed={model.stop} onPress={() => update(() => { model.stop = !model.stop; })}>Stop on failure</PanelKey>
        <PanelKey disabled={!mask.failure} pressed={model.showFailure}
          onPress={() => update(() => { model.showFailure = !model.showFailure; })}>Failed trace</PanelKey>
        <PanelKey onPress={() => update(() => { model.showFailure = false; mask.reset(stamp ?? NaN); })}>Reset test</PanelKey>
        <PanelKey onPress={() => clear(() => {})}>Remove mask</PanelKey>
      </div>
      <div className="sa-result">Pass {mask.passed} · Fail {mask.failed}
        <output data-alert={mask.lastResult === "Fail"}>{mask.lastResult ?? "Waiting for next trace"}</output>
      </div>
    </>}
  </>;
}
