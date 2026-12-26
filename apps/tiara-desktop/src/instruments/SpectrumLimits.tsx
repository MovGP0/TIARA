import { useState } from "react";
import { PanelKey } from "./controls/PanelControls";
import type { Boundary, SpectrumMask } from "./spectrumTypes";

const draft = (line: Boundary) => ({ enabled: line.enabled, text: line.points.map(p => p.join(" ")).join("\n") });

function parse(line: ReturnType<typeof draft>): Boundary
{
  const points = line.text.split("\n").filter(row => row.trim()).map((row): [number, number] =>
  {
    const pair = row.trim().split(/\s+/).map(Number);
    if (pair.length !== 2 || !pair.every(Number.isFinite)) { throw new Error("Enter frequency and level on each line."); }
    return [pair[0], pair[1]];
  });
  return { enabled: line.enabled, points };
}

export function SpectrumLimits({ mask, unit, apply, clear }: {
  mask: SpectrumMask; unit: string; apply: (mask: SpectrumMask) => void; clear: () => void;
})
{
  const [lines, edit] = useState(() => ({ upper: draft(mask.upper), lower: draft(mask.lower) }));
  const [error, report] = useState("");
  function save()
  {
    try
    {
      const current = { upper: parse(lines.upper), lower: parse(lines.lower) };
      report("");
      apply(current);
    }
    catch (why) { report(String(why)); }
  }
  return <>
    <small>Enter Hz and {unit} separated by a space, one point per line. Levels interpolate linearly in dB and stay constant beyond the endpoints. Missing levels fail the test.</small>
    {(["upper", "lower"] as const).map(side =>
    {
      const label = side === "upper" ? "Upper limit" : "Lower limit";
      const line = lines[side];
      return <div key={side}>
        <label><input type="checkbox" checked={line.enabled}
          onChange={event => edit({ ...lines, [side]: { ...line, enabled: event.target.checked } })} />{label}</label>
        <textarea rows={3} aria-label={label + " points"} placeholder={"1000 -10\n10000 -15"} value={line.text}
          onChange={event => edit({ ...lines, [side]: { ...line, text: event.target.value } })} />
      </div>;
    })}
    {error && <span role="alert">{error}</span>}
    <PanelKey onPress={save}>Apply limits</PanelKey>
    <PanelKey onPress={clear}>Clear statistics</PanelKey>
  </>;
}
