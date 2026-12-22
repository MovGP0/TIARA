import type { LcrControl, LcrPanel } from "./lcrTypes";
import type { LcrProfile } from "./preferenceTypes";

const angleScales = { deg: 1, rad: Math.PI / 180, gon: 10 / 9 };
const suffix = { deg: "°", rad: " rad", gon: " gon" };

export function angleText(degrees: number, unit: LcrProfile["angle"])
{
  return Number((degrees * angleScales[unit]).toFixed(unit === "rad" ? 6 : 3)) + suffix[unit];
}

export function AngleThreshold({ profile, send }: { profile: LcrProfile; send: (action: LcrControl) => void })
{
  const { angle, threshold } = profile;
  const scale = angleScales[angle];
  const places = angle === "rad" ? 6 : 3;
  const fromDegrees = (value: number) => Number((value * scale).toFixed(places));
  const label = { deg: "Degrees", rad: "Radians", gon: "Gon" }[angle];
  return <details className="lcr-setup">
    <summary>Ai threshold · {angleText(threshold, angle)}</summary>
    <form className="lcr-row" onSubmit={event =>
    {
      event.preventDefault();
      const degrees = Math.round(Number(new FormData(event.currentTarget).get("angle")) / scale);
      event.currentTarget.reset();
      send({ type: "threshold", degrees });
    }}>
      <label>{label}<input key={angle + threshold} type="number" step="any" required name="angle"
        min={fromDegrees(5)} max={fromDegrees(45)} defaultValue={fromDegrees(threshold)} /></label>
      <button className="vi-key" type="submit">Apply</button>
    </form>
    <small>Rounded to the nearest degree.</small>
  </details>;
}

export function FormatSelectors({ panel, send }: { panel: LcrPanel; send: (action: LcrControl) => void })
{
  const { representation, angle, settings } = panel.profile;
  return <div className="lcr-row lcr-format">
    <label>Readout<select value={representation} disabled={settings.function === "dcr" || !!panel.prompt}
      onChange={event => send({ type: "representation", value: event.target.value as LcrProfile["representation"] })}>
      <option value="component">LCR</option>
      <option value="rectangular">R + jX</option>
      <option value="polar">|Z| ∠ φ</option>
    </select></label>
    <label>Angle<select value={angle} disabled={!!panel.prompt}
      onChange={event => send({ type: "angle", value: event.target.value as LcrProfile["angle"] })}>
      <option value="deg">deg</option><option value="rad">rad</option><option value="gon">gon</option>
    </select></label>
  </div>;
}
