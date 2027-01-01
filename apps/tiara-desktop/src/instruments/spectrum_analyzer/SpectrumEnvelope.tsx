import { Rsx } from "../Rsx";
import { Dial } from "../controls/Dial";
import { readingText } from "../controls/units";
import type { Envelope, EnvelopePoint, SpectrumSettings, ZeroSpan } from "../spectrumTypes";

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
  return <Rsx view="SpectrumDisplay" snapshot={{
    reference: "Center " + readingText(centerHz, "Hz"), label: "Carrier envelope over time",
    video: videoDbm === null ? null : y(videoDbm),
    traces: sweep ? [{points: sweep.points.map(p => x(p) + "," + y(p.dbm)).join(" ")}] : [],
    markers: sweep?.markers.map(p => ({x:x(p), y:y(p.dbm), label:marker(p)})) ?? [], bands: [],
    axis: ["0 s", "Time · " + time(duration / 10) + "/div", time(duration)],
    trigger: ["Ref " + reference + " dBm · 10 dB/div", videoDbm === null ? "Free run" : "Video > " + level(videoDbm),
      running ? waiting ? "Waiting for video trigger" : "Capturing" : sweep ? "Sweep complete" : "Awaiting sweep"],
    delta: a && b && "Δt " + time(b.seconds - a.seconds) + " · Δ " + (a.dbm === null || b.dbm === null ? "—" : Number((b.dbm - a.dbm).toFixed(3)) + " dB"),
    details: sweep && "Sweep start " + time(sweep.startPs / 1e12) + " · " + sweep.points.length + " points",
  }} />;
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
  return <Rsx view="SpectrumEnvelope" snapshot={{detector,video:videoDbm !== null}}
    send={(patch: Partial<ZeroSpan>) => apply({...setup, ...patch})} slots={{
      plot: <TimePlot envelope={envelope} reference={settings.referenceDbm} running={running} />,
      setup: <>
        <Dial label="Center frequency" unit="Hz" min={1} max={1.5e9} coarse={2} fine={1.01}
          logarithmic value={centerHz} onChange={centerHz => apply({ ...setup, centerHz })} />
        <Dial label="Sweep time" unit="s" min={20e-6} max={7500} logarithmic coarse={2} fine={1.01}
          value={sweepSeconds} onChange={duration => apply({ ...setup, sweepSeconds: duration,
            markersSeconds: [Math.min(duration, markersSeconds[0]), Math.min(duration, markersSeconds[1])] })} />
      </>,
      trigger: videoDbm !== null && <Dial label="Trigger level (dBm)" unit="" min={-300} max={50} coarse={10} fine={1} value={videoDbm}
          onChange={videoDbm => apply({ ...setup, videoDbm })} />,
      reference: <Dial label="Reference (dBm)" unit="" min={-200} max={100} coarse={10} fine={0.1}
          value={settings.referenceDbm} onChange={referenceDbm => change({ referenceDbm })} />,
      markers: markersSeconds.map((value, i) => <Dial label={"Time marker " + (i + 1)} key={i} unit="s" min={0} max={sweepSeconds}
        value={value} coarse={sweepSeconds / 10} fine={sweepSeconds / 256} onChange={target =>
          apply({ ...setup, markersSeconds: i ? [markersSeconds[0], target] : [target, markersSeconds[1]] })} />),
    }} />;
}
