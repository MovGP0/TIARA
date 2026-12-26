import { Dial } from "./controls/Dial";
import { readingText } from "./controls/units";
import type { Envelope, EnvelopePoint, SpectrumSettings, ZeroSpan } from "./spectrumTypes";

const time = (seconds: number) => readingText(seconds, "s");
const level = (dbm: number | null) => dbm === null ? "—" : Number(dbm.toFixed(3)) + " dBm";
const marker = (point: EnvelopePoint) => time(point.seconds) + " · " + level(point.dbm);

export function zeroSpanDefaults(settings: SpectrumSettings): ZeroSpan
{
  const centerHz = Math.max(1, (settings.startHz + settings.stopHz) / 2);
  const sweepSeconds = Math.max(20e-6, 64 / centerHz);
  return { centerHz, sweepSeconds, detector: settings.detector, videoDbm: null, markersSeconds: [0, sweepSeconds / 2] };
}

function TimePlot({ envelope, reference, running }: { envelope: Envelope; reference: number; running: boolean })
{
  const { sweep, settings, waiting } = envelope;
  const { videoDbm, centerHz, sweepSeconds } = settings;
  const duration = sweep?.durationSeconds ?? sweepSeconds;
  const x = (point: EnvelopePoint) => point.seconds / duration * 1000;
  const y = (dbm: number | null) => dbm === null ? 400 : Math.min(400, Math.max(0, 4 * (reference - dbm)));
  const [a, b] = sweep?.markers ?? [];
  return <div className="receiver-screen">
    <div className="receiver-row">
      <b>Center {readingText(centerHz, "Hz")}</b>
      <span>Ref {reference} dBm · 10 dB/div</span>
    </div>
    <div className="receiver-grid" role="img" aria-label="Carrier envelope over time">
      <svg viewBox="0 0 1000 400" preserveAspectRatio="none" aria-hidden="true">
        {videoDbm !== null && <line x1={0} x2={1000} y1={y(videoDbm)} y2={y(videoDbm)} style={{ stroke: "#96f2cc" }} />}
        {sweep && <polyline points={sweep.points.map(p => x(p) + "," + y(p.dbm)).join(" ")} />}
        {sweep?.markers.map((p, i) => <line key={i} x1={x(p)} x2={x(p)} y1={0} y2={400}
          style={{ stroke: i ? "#ebbaff" : "#72ddff" }} />)}
      </svg>
      {sweep?.markers.map((p, i) => <i key={i} style={{ left: x(p) / 10 + "%", top: y(p.dbm) / 4 + "%" }}>{i + 1}</i>)}
    </div>
    <div className="receiver-row"><span>0 s</span><b>Time · {time(duration / 10)}/div</b><span>{time(duration)}</span></div>
    <div className="receiver-row">
      <span>{videoDbm === null ? "Free run" : "Video > " + level(videoDbm)}</span>
      <span>{running ? waiting ? "Waiting for video trigger" : "Capturing" : sweep ? "Sweep complete" : "Awaiting sweep"}</span>
    </div>
    {sweep && a && b && <>
      <div className="receiver-row"><strong>1 · {marker(a)}</strong><em>2 · {marker(b)}</em></div>
      <div>Δt {time(b.seconds - a.seconds)} · Δ {a.dbm === null || b.dbm === null ? "—" : Number((b.dbm - a.dbm).toFixed(3)) + " dB"}</div>
      <div>Sweep start {time(sweep.startPs / 1e12)} · {sweep.points.length} points</div>
    </>}
  </div>;
}

interface Props
{
  settings: SpectrumSettings;
  envelope: Envelope;
  running: boolean;
  apply: (next: ZeroSpan) => void;
  change: (next: Partial<SpectrumSettings>) => void;
}

export function EnvelopePanel({ envelope, settings, running, apply, change }: Props)
{
  const setup = envelope.settings;
  const { centerHz, sweepSeconds, markersSeconds, detector, videoDbm } = setup;
  const averaging = detector === "rms" || detector === "voltageAverage";
  const video = videoDbm !== null;
  return <>
    <div className="receiver">
      <TimePlot envelope={envelope} reference={settings.referenceDbm} running={running} />
      <fieldset className="receiver-bank">
        <Dial label="Center frequency" unit="Hz" min={1} max={1.5e9} coarse={2} fine={1.01}
          logarithmic value={centerHz} onChange={centerHz => apply({ ...setup, centerHz })} />
        <Dial label="Sweep time" unit="s" min={20e-6} max={7500} logarithmic coarse={2} fine={1.01}
          value={sweepSeconds} onChange={duration => apply({ ...setup, sweepSeconds: duration,
            markersSeconds: [Math.min(duration, markersSeconds[0]), Math.min(duration, markersSeconds[1])] })} />
        <label>Detector<select value={detector}
          onChange={event => apply({ ...setup, detector: event.target.value as ZeroSpan["detector"] })}>
          <option value="sample">Sample</option><option value="peak">Peak</option>
          <option value="negativePeak">Negative peak</option><option value="normal">Normal</option>
          <option disabled={video} value="voltageAverage">Voltage average</option><option disabled={video} value="rms">RMS</option>
        </select></label>
        <label>Trigger<select value={video ? "video" : "free"}
          onChange={event => apply({ ...setup, videoDbm: event.target.value === "video" ? 0 : null })}>
          <option value="free">Free run</option><option value="video" disabled={averaging}>Video</option>
        </select></label>
        {video && <Dial label="Trigger level (dBm)" unit="" min={-300} max={50} coarse={10} fine={1} value={videoDbm}
          onChange={videoDbm => apply({ ...setup, videoDbm })} />}
        <small>Video waits for the carrier level to exceed the threshold. RMS and voltage average require free run.</small>
        <Dial label="Reference (dBm)" unit="" min={-200} max={100} coarse={10} fine={0.1}
          value={settings.referenceDbm} onChange={referenceDbm => change({ referenceDbm })} />
      </fieldset>
    </div>
    <div className="bench-fields">
      {markersSeconds.map((value, i) => <Dial label={"Time marker " + (i + 1)} key={i} unit="s" min={0} max={sweepSeconds}
        value={value} coarse={sweepSeconds / 10} fine={sweepSeconds / 256} onChange={target =>
          apply({ ...setup, markersSeconds: i ? [markersSeconds[0], target] : [target, markersSeconds[1]] })} />)}
    </div>
    <small>Each estimate fits eight samples near one carrier cycle. Choose a sweep of 2 to 131072 cycles.
      Press Zero span again to return to the swept analyzer.</small>
  </>;
}
