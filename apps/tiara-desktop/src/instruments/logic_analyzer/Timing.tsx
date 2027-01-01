import { useState } from "react";
import { Rsx } from "../Rsx";
import type { LogicCapture, LogicSettings, Transition } from "../digitalTypes";
import "../logic-display.css";

type Reference = Pick<LogicCapture, "startPs" | "endPs" | "triggerPs"> & {
  samples: Transition[]; label: string; lane: number; visible: boolean; shiftNs: number;
};
type Command =
  | { type: "SelectCommand"; lane: number }
  | { type: "OrderCommand"; order: number[] }
  | { type: "HeightCommand"; height: number }
  | { type: "ColorCommand"; index: number; color: string }
  | { type: "SaveCommand" | "RemoveCommand"; slot: number }
  | { type: "OverlayCommand"; slot: number; patch: Partial<Reference> };

function replace<T>(items: T[], index: number, value: T): T[] {
  return items.map((old, i) => i === index ? value : old);
}

// Retain saved captures across document switches, even while the renderer is suspended.
export function Timing({ capture, settings, selected, select }: {
  capture?: LogicCapture | null; settings: LogicSettings; selected: number; select: (i: number) => void;
}) {
  const [colors, paint] = useState(["#88f3c6", "#83c6fa", "#ffda64"]);
  const [order, arrange] = useState(() => settings.channels.map((_, i) => i));
  const [heights, resize] = useState(() => order.map(() => 26));
  const [refs, store] = useState<(Reference | null)[]>([null, null]);
  function dispatch(command: Command) {
    switch (command.type) {
      case "SelectCommand": return select(command.lane);
      case "OrderCommand": return arrange(command.order);
      case "HeightCommand": return resize(previous => replace(previous, selected, command.height));
      case "ColorCommand": return paint(previous => replace(previous, command.index, command.color));
      case "SaveCommand": {
        if (!capture?.channels[selected]?.length || !settings.channels[selected].enabled) { return; }
        const { startPs, endPs, triggerPs } = capture;
        return store(previous => replace(previous, command.slot, {
          startPs, endPs, triggerPs, samples: structuredClone(capture.channels[selected]),
          label: settings.channels[selected].label || "D" + selected, lane: selected, visible: true, shiftNs: 0,
        }));
      }
      case "RemoveCommand": return store(previous => replace(previous, command.slot, null));
      case "OverlayCommand": return store(previous => previous.map((item, index) =>
        item && index === command.slot ? { ...item, ...command.patch } : item));
    }
  }
  return <Rsx view="LogicTiming" send={dispatch} snapshot={{
    capture: capture && { ...capture, events: undefined }, channels: settings.channels, cursors: settings.cursors,
    selected, colors, heights, order, refs,
  }} />;
}
