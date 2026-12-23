import type { Pin } from "./types";

export function PadBonds({ bonds, pins }: { bonds?: string[][]; pins: Pin[] })
{
  if (!bonds?.length) { return null; }
  const names = new Map(pins.map(pin => [pin.number, pin.name]));
  const groups = bonds.filter(group => group.every(number => names.has(number)));
  if (!groups.length) { return null; }
  const label = (number: string) => {
    const name = names.get(number);
    return name && name !== "~" ? `${number} (${name})` : number;
  };
  return <div className="pad-bonds" role="group" aria-label="Internal connections">
    <strong>Internally connected pads</strong>
    <ul>{groups.map(group => <li key={group[0]}>{group.map(label).join(" ↔ ")}</li>)}</ul>
    <small>Wiring any pad in a group connects the entire group to that net.</small>
  </div>;
}
