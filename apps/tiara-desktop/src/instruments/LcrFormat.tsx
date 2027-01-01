import { Rsx } from "./Rsx";
import type { LcrControl } from "./lcrTypes";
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
  return <Rsx view="LcrThreshold" snapshot={{ label, summary: angleText(threshold, angle),
    min: fromDegrees(5), max: fromDegrees(45), value: fromDegrees(threshold) }}
    send={(value: number) => send({ type: "threshold", degrees: Math.round(value / scale) })} />;
}
