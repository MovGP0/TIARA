import { useId } from "react";
import { Rsx } from "../instruments/Rsx";
import type { Part, Point } from "../types";

type PlacementCommand = { at: Point; rotation: Part["rotation"] };

export function ComponentPlacementFields({ part, disabled, rotationDisabled, onApply }: {
  part: Part;
  disabled: boolean;
  rotationDisabled: boolean;
  onApply: (at: Point, rotation: Part["rotation"]) => void;
}) {
  const rotationId = useId();
  return <Rsx view="ComponentPlacementFields" key={JSON.stringify([part.id, part.at, part.rotation])}
    snapshot={{ at: part.at, rotation: part.rotation, rotationId, disabled, rotationDisabled }}
    send={({ at, rotation }: PlacementCommand) => onApply(at, rotation)} />;
}
