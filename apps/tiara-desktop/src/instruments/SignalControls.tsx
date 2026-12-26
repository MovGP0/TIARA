import { useState } from "react";
import type { SignalBand, SignalMask, SignalSettings, SignalWindow } from "./signalTypes";
import { PanelKey } from "./controls/PanelControls";
import { readingText } from "./controls/units";

export type ChangeSignal = (patch: Partial<SignalSettings>) => void;
const hz = (frequency: number) => readingText(frequency, "Hz");

export function BandControls({ settings, band, change }: {
  settings: SignalSettings; band?: SignalBand; change: ChangeSignal;
})
{
  const { samples, window = "rectangular", rbw, centerHz, spanHz } = settings;
  const limit = band?.nyquistHz ?? settings.sampleRateHz / 2;
  const largest = 2 ** Math.floor(Math.log2(samples));
  const resolutions = Array.from({ length: window === "rectangular" ? 1 : 6 }, (_, index) => largest / (2 ** index)).filter(size => size >= 16);
  return <>
    <div className="bench-pair">
      <label>FFT window<select value={window} onChange={(event) =>
      {
        const value = event.target.value as SignalWindow;
        change({ window: value, rbw: value === "rectangular" && rbw ? 1 : rbw });
      }}>
        <option value="rectangular">Rectangular</option><option value="hann">Hann</option>
        <option value="flatTop">Flat top</option><option value="blackmanHarris">Blackman–Harris</option>
        <option value="gaussian">Gaussian</option><option value="kaiser">Kaiser</option>
      </select></label>
      <label>RBW preset<select value={rbw ?? ""} onChange={event => change({ rbw: Number(event.target.value) || null })}>
        <option value="">Manual</option>
        {resolutions.map((size, i) => <option key={size} value={i + 1}>RBW{i + 1} · {size} pt</option>)}
      </select></label>
    </div>
    <form className="sa-fields" key={[centerHz, spanHz, limit].join("/")} onSubmit={event =>
    {
      event.preventDefault();
      const values = new FormData(event.currentTarget);
      change({ centerHz: Number(values.get("center")), spanHz: Number(values.get("span")) });
    }}>
      <div className="bench-pair">
        <label>Center (Hz)<input name="center" defaultValue={centerHz ?? limit / 2} type="number" step="any" min={0} required /></label>
        <label>Span (Hz)<input name="span" defaultValue={spanHz ?? limit} type="number" step="any" min={0} required /></label>
      </div>
      <div className="bench-pair">
        <button className="vi-key" type="submit">Set band</button>
        <PanelKey onPress={() => change({ centerHz: null, spanHz: null })}>Full span</PanelKey>
      </div>
    </form>
    {band && <div className="sa-readout">
      <span>RBW <b>{hz(band.rbwHz)}</b></span><span>Bin <b>{hz(band.binHz)}</b></span>
      <span>Nyquist <b>{hz(band.nyquistHz)}</b></span>
    </div>}
  </>;
}

export function defaultMask(band?: SignalBand): SignalMask {
  return { startHz: band?.firstHz ?? 0, stopHz: band?.lastHz ?? 0, upper: [0.1, 0.1], lower: null, criterion: "inside" };
}

export function FrequencyMask({ mask, change }: { mask: SignalMask; change: ChangeSignal })
{
  const [upper, setUpper] = useState(!!mask.upper);
  const [lower, setLower] = useState(!!mask.lower);
  return <form className="sa-fields sa-mask" onSubmit={event =>
  {
    event.preventDefault();
    const data = new FormData(event.currentTarget);
    const number = (name: string) => Number(data.get(name));
    change({ trigger: "mask", mask: {
      startHz: number("start"), stopHz: number("stop"),
      criterion: data.get("criterion") as SignalMask["criterion"],
      upper: upper ? [number("upper0"), number("upper1")] : null,
      lower: lower ? [number("lower0"), number("lower1")] : null,
    } });
  }}>
    <div className="bench-pair">
      <label>Start (Hz)<input type="number" name="start" min={0} step="any" required defaultValue={mask.startHz} /></label>
      <label>Stop (Hz)<input type="number" name="stop" min={0} step="any" required defaultValue={mask.stopHz} /></label>
    </div>
    {(["upper", "lower"] as const).map(key =>
    {
      const active = key === "upper" ? upper : lower;
      const label = key === "upper" ? "Upper" : "Lower";
      return <div key={key}>
        <label className="sa-switch"><input type="checkbox" checked={active}
          onChange={event => (key === "upper" ? setUpper : setLower)(event.target.checked)} />{label} mask (V RMS)</label>
        <div className="bench-pair">
          {[0, 1].map(index => <input key={index} aria-label={label + (index ? " stop" : " start")} type="number"
            disabled={!active} name={key + index} min={0} required step="any" defaultValue={mask[key]?.[index] ?? (key === "upper" ? 0.1 : 0.01)} />)}
        </div>
      </div>;
    })}
    <label>Criterion<select name="criterion" defaultValue={mask.criterion}>
      <option value="inside">Inside</option><option value="outside">Outside</option>
      <option value="enter">Enter</option><option value="leave">Leave</option>
      <option value="enterLeave">Enter then leave</option><option value="leaveEnter">Leave then enter</option>
    </select></label>
    <button className="vi-key" type="submit" disabled={!upper && !lower}>Apply mask</button>
  </form>;
}
