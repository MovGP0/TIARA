import type { GeneratorLink, GeneratorSettings, Relation } from "../../src/instruments/generatorTypes";
const disabled = (): Relation => ({ kind: "deviation", enabled: false, value: 0 });
const axes = [
  ["frequency", "frequencyHz", 1e-6, 25e6],
  ["amplitude", "amplitudeVpp", 0, 20],
  ["phase", "phaseDegrees", -360, 360],
] as const;

// Synthesize the native acknowledgement for the two sine outputs used by these tests.
// Keep the original IPC request intact so the tests can inspect the edited channel.
export function linkedSettings(previous: GeneratorSettings, request: GeneratorSettings | GeneratorLink)
{
  const next = structuredClone("channels" in request ? request : previous);
  if ("copy" in request)
  {
    const source = request.copy.from - 1;
    next.channels[1 - source] = structuredClone(next.channels[source]);
    return next;
  }
  if ("track" in request) { next.track = request.track; }
  if (next.track && next.track !== "off")
  {
    next.channels[1] = structuredClone(next.channels[0]);
    return next;
  }
  if ("couple" in request)
  {
    next.coupling ??= { frequency: disabled(), amplitude: disabled(), phase: disabled() };
    next.coupling[request.couple.axis] = request.couple.relation;
  }
  const [a, b] = next.channels;
  for (const [axis, field, min, max] of axes)
  {
    const relation = next.coupling?.[axis];
    if (!relation?.enabled) { continue; }
    const ratio = relation.kind === "ratio" ? relation.value : 1;
    const delta = relation.kind === "deviation" ? relation.value : 0;
    const lower = Math.max(min, (min - delta) / ratio);
    const upper = Math.min(max, (max - delta) / ratio);
    if (lower > upper) { throw new Error("No values meet this relation within both channels' limits."); }
    const edited = b[field] !== previous.channels[1][field] ? (b[field] - delta) / ratio : a[field];
    a[field] = Math.max(lower, Math.min(upper, edited));
    b[field] = a[field] * ratio + delta;
  }
  return next;
}
