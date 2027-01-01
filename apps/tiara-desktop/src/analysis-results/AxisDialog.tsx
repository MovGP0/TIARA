import { useLayoutEffect, useRef, useState } from "react";
import * as bridge from "../bridge";
import { Dialog } from "../shared/Dialog";
import { Rsx } from "../instruments/Rsx";
import type { DigitalLane } from "../analysis";
import type { AxisFont, AxisKey, AxisPresentation } from "./axes";
import { amplitudeTitle } from "./amplitude";

type FontCommand = { type: "change" | "pick"; font: AxisFont };
type FontKey = "axis" | "number";
type FontResponse = { id: number; key: FontKey; font: AxisFont };
type AxisCommand =
  | { type: "apply"; value: AxisPresentation }
  | { type: "pick"; key: FontKey; font: AxisFont }
  | { type: "invalid"; message: string }
  | { type: "cancel" };

function theme(button: HTMLButtonElement) {
  return getComputedStyle(button).getPropertyValue("--muted").trim();
}

export function FontFields({ label, font, onChange, onPick }: {
  label: string; font: AxisFont; onChange: (font: AxisFont) => void;
  onPick: (font: AxisFont, themeColor: string, source: HTMLButtonElement) => Promise<void>;
})
{
  const host = useRef<HTMLDivElement>(null);
  function dispatch(command: FontCommand) {
    if (command.type === "change") { onChange(command.font); return; }
    const button = host.current?.querySelector("button");
    if (button) { void onPick(command.font, theme(button), button); }
  }
  return <div ref={host} style={{ display: "contents" }}>
    <Rsx view="AxisFontFields" snapshot={{ label, font }} send={dispatch} />
  </div>;
}

export function AxisDialog({ axis, lane, presentation, imported, amplitudeLimits, helpAvailable, onHelp, onCancel, onSubmit }: {
  axis: AxisKey; lane?: DigitalLane; presentation: AxisPresentation; imported: boolean; helpAvailable: boolean;
  amplitudeLimits?: (scale: AxisPresentation["scale"]) => [number, number];
  onHelp: () => Promise<void>; onCancel: () => void; onSubmit: (value: AxisPresentation) => Promise<void>;
})
{
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [submit, setSubmit] = useState(0);
  const [picked, setPicked] = useState<FontResponse>();
  const host = useRef<HTMLDivElement>(null);
  const running = useRef(false);
  const pickerFocus = useRef<HTMLButtonElement | null>(null);
  const [ranges] = useState(() => amplitudeLimits && Object.fromEntries(
    (["linear", "logarithmic", "decibels"] as const).map(scale => [scale, {
      limits: scale === presentation.scale ? [presentation.lower, presentation.upper] : amplitudeLimits(scale),
      title: amplitudeTitle(presentation.title, scale),
    }]),
  ));

  useLayoutEffect(() => {
    if (!busy && pickerFocus.current) {
      if (pickerFocus.current.isConnected) { pickerFocus.current.focus(); }
      pickerFocus.current = null;
    }
  }, [busy]);

  async function dispatch(command: AxisCommand) {
    if (running.current) { return; }
    if (command.type === "cancel") { onCancel(); return; }
    if (command.type === "invalid") { setError(command.message); return; }
    running.current = true;
    setBusy(true); setError("");
    try {
      if (command.type === "apply") { await onSubmit(command.value); return; }
      const button = host.current?.querySelector<HTMLButtonElement>(`[data-font-key="${command.key}"]`);
      if (!button) { return; }
      pickerFocus.current = button;
      const font = await bridge.chooseAxisFont(command.font, theme(button));
      if (font) { setPicked(previous => ({ id: (previous?.id ?? 0) + 1, key: command.key, font })); }
    } catch (reason) { setError(String(reason)); }
    finally { running.current = false; setBusy(false); }
  }

  return <Dialog title={lane ? "Digital lane axis properties" : `${axis.toUpperCase()} axis properties`}
    busy={busy} error={error} helpAvailable={helpAvailable} onCancel={onCancel} submitDisabled={lane?.sharedAxis}
    onHelp={() => void onHelp().catch(reason => setError(String(reason)))} onSubmit={() => setSubmit(value => value + 1)}>
    <div ref={host} style={{ display: "contents" }} onInput={() => setError("")}>
      <Rsx key={lane ? `${lane.yAxis}-${lane.name}` : axis} view="AxisDialog" send={dispatch} snapshot={{
        presentation, imported, ranges, submit, picked,
        lane: lane && { name: lane.name, sourceName: lane.sourceName, sharedAxis: lane.sharedAxis },
      }} />
    </div>
  </Dialog>;
}
