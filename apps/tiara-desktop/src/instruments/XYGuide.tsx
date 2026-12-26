import { memo, useState } from "react";
import { frequencyRatios, interceptPhase, lissajous, type FrequencyRatio } from "./xyLissajous";
import type { XYSettings } from "./xyTypes";

const Legend = memo(function Legend({ ratio }: { ratio: FrequencyRatio })
{
  return <div className="xy-legend">
    {[0, 45, 90, 135, 180, 225, 270, 315].map(angle =>
      <div key={angle}>
        <svg viewBox="-50 -50 100 100" role="img" aria-label={ratio + " at " + angle + "°"}>
          <path d="M-50 0H50 M0 -50V50" stroke="#536a79" />
          <polyline fill="none" stroke="#ffda64" strokeWidth="2"
            points={lissajous(ratio, angle).map(({ x, y }) => (x * 42).toFixed(2) + "," + (-y * 42).toFixed(2)).join(" ")} />
        </svg>
        {angle}°
      </div>)}
  </div>;
});

function Example({ settings, ratio }: { settings: XYSettings; ratio: FrequencyRatio })
{
  const result = interceptPhase(settings, ratio);
  if (result === "unequal")
  {
    return <p>For unequal frequencies the phase difference changes with time. Compare the lobes.
      The angles above set the starting phase of Y.</p>;
  }
  const instructions = {
    inactive: "Turn on Cursors to try the intercept method.",
    center: "Set X A to 0 V to read the vertical intercept.",
    zero: "Both peak amplitudes must be nonzero. Check X B and Y B.",
    range: "The intercept exceeds the peak. Check Y A and Y B.",
  };
  return <>
    <p>For two zero-centered sinusoids, set <b>X A</b> to 0 V and <b>Y A</b> to the trace there.
      Set <b>X B</b> and <b>Y B</b> to the respective peaks.</p>
    {typeof result === "string" ? <p>{instructions[result]}</p> :
      <output aria-label="Possible phase differences">
        |Y A / Y B| = {Number(result.fraction.toPrecision(5))} · {result.rising === 90 ? "±90°" :
          <>Rising tilt {Number(result.rising.toFixed(2))}° · Falling tilt {Number(result.falling.toFixed(2))}°</>}
      </output>}
    <p>Rising tilt (quadrants I and III) gives 0° to 90°. Falling tilt (II and IV) gives 90° to 180°.
      Use a time trace to tell which signal leads.</p>
  </>;
}

export function XYGuide({ settings }: { settings: XYSettings })
{
  const [ratio, setRatio] = useState<FrequencyRatio>("1:1");
  return <section className="xy-guide" aria-label="Lissajous guide">
    <div className="receiver-row">
      <b>Lissajous · Y starting phase</b>
      <label>Frequency ratio Y:X <select value={ratio} onChange={event => setRatio(event.target.value as FrequencyRatio)}>
        {frequencyRatios.map(value => <option key={value}>{value}</option>)}
      </select></label>
    </div>
    <Legend ratio={ratio} />
    <Example settings={settings} ratio={ratio} />
  </section>;
}
