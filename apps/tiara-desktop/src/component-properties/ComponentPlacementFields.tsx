import { useId, useState } from "react";
import type { Part, Point } from "../types";

const MIN_COORDINATE = -2_147_483_648;
const MAX_COORDINATE = 2_147_483_647;
const rotations = ["None", "Quarter", "Half", "ThreeQuarters"] as const;

function validCoordinate(text: string)
{
  const value = Number(text);
  return text !== "" && Number.isInteger(value) && value >= MIN_COORDINATE && value <= MAX_COORDINATE;
}

export function ComponentPlacementFields({ part, disabled, rotationDisabled, onApply }: {
  part: Part;
  disabled: boolean;
  rotationDisabled: boolean;
  onApply: (at: Point, rotation: Part["rotation"]) => void;
})
{
  const [x, setX] = useState(String(part.at.x));
  const [y, setY] = useState(String(part.at.y));
  const [rotation, setRotation] = useState(part.rotation);
  const rotationId = useId();
  const at = { x: Number(x), y: Number(y) };
  const valid = validCoordinate(x) && validCoordinate(y);
  const changed = at.x !== part.at.x || at.y !== part.at.y || rotation !== part.rotation;

  return <form className="component-placement" onKeyDown={(event) => event.stopPropagation()} onSubmit={(event) =>
  {
    event.preventDefault();
    if (!disabled && valid && changed) { onApply(at, rotation); }
  }}>
    <fieldset disabled={disabled}>
      <legend>Position (grid)</legend>
      <div className="component-position">
        <label>X<input type="number" required min={MIN_COORDINATE} max={MAX_COORDINATE} step={1}
          value={x} onChange={(event) => setX(event.target.value)} /></label>
        <label>Y<input type="number" required min={MIN_COORDINATE} max={MAX_COORDINATE} step={1}
          value={y} onChange={(event) => setY(event.target.value)} /></label>
      </div>
      <div className="component-rotation">
        <label htmlFor={rotationId}>Rotation</label>
        <select id={rotationId} value={rotation} disabled={rotationDisabled}
          onChange={(event) => setRotation(event.target.value as Part["rotation"])}>
          {rotations.map((value, index) => <option key={value} value={value}>{index * 90}°</option>)}
        </select>
      </div>
      {!valid && <p className="component-position-error">Enter whole grid coordinates within the supported range.</p>}
      <button type="submit" disabled={!valid || !changed}>Apply placement</button>
    </fieldset>
  </form>;
}
