import { Rsx } from "../instruments/Rsx";
import type { Row } from "./review";
import type { Candidate, Point, Scan } from "./types";

interface Props {
  image: Scan;
  circuit: Candidate;
  selected: Row;
  select: (row: Row) => void;
  move: (index: number, point: Point) => void;
  visible: boolean;
  zoom: number;
}

type OverlayCommand = { Select: Row } | { Move: { pin: number; point: Point } };

export function Overlay({ image, circuit, selected, select, move, visible, zoom }: Props)
{
  const { width, height, preview } = image;
  function send(command: OverlayCommand) {
    if ("Select" in command) select(command.Select);
    else move(command.Move.pin, command.Move.point);
  }
  return <Rsx view="ImageOverlay" snapshot={{ width, height, circuit, selected, visible, zoom }} send={send}
    slots={{ bitmap: <image href={preview} width={width} height={height} /> }} />;
}
