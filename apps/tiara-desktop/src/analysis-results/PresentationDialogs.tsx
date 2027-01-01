import { useLayoutEffect, useRef, useState } from "react";
import "./curve-fields.css";
import { Dialog } from "../shared/Dialog";
import type { CurvePresentation, PlotPen, ResultDefaults } from "./presentation";
import { Rsx } from "../instruments/Rsx";

interface Common { helpAvailable: boolean; onHelp: () => Promise<void>; onCancel: () => void }

function useThemePen(colorIndex: number)
{
  const probe = useRef<HTMLSpanElement>(null);
  const [themeColor, setThemeColor] = useState("#000000");
  useLayoutEffect(() =>
  {
    const color = probe.current && getComputedStyle(probe.current).color;
    const channels = color?.match(/\d+/g)?.slice(0, 3).map(Number);
    if (channels?.length === 3) { setThemeColor(`#${channels.map((value) => value.toString(16).padStart(2, "0")).join("")}`); }
  }, [colorIndex]);
  return { theme: themeColor, probe: <span hidden ref={probe} className={`color-${colorIndex % 8}`} /> };
}

type Message<T> = "DirtyEvent" | { ErrorEvent: string } | { SubmitCommand: T };

export function PresentationEditor<T>({ initial, options, colorIndex, title, className, onSubmit, ...common }: Common & {
  initial: T; options: { kind: string; [key: string]: unknown }; colorIndex: number;
  title: string; className?: string; onSubmit: (draft: T) => void | Promise<void>;
})
{
  const { theme, probe } = useThemePen(colorIndex);
  const [submit, request] = useState(0);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  async function dispatch(message: Message<T>) {
    if (message === "DirtyEvent") { setError(""); return; }
    if ("ErrorEvent" in message) { setError(message.ErrorEvent); return; }
    setBusy(true); setError("");
    try { await onSubmit(message.SubmitCommand); }
    catch (reason) { setError(String(reason)); }
    finally { setBusy(false); }
  }
  return <Dialog title={title} className={className} busy={busy} error={error} onCancel={common.onCancel}
    helpAvailable={common.helpAvailable} onHelp={() => void common.onHelp().catch(reason => setError(String(reason)))}
    onSubmit={() => request(previous => previous + 1)}>
    {probe}
    <Rsx<Message<T>> view="ResultPresentation" snapshot={{ initial, options, theme, submit }} send={dispatch} />
  </Dialog>;
}

export function DefaultPresentationDialog({ kind, defaults, onSubmit, ...common }: Common & { kind: "width" | "vectorStyle"; defaults: ResultDefaults; onSubmit: (value: number) => Promise<void> })
{
  return <PresentationEditor {...common} key={kind} colorIndex={0} options={{ kind }}
    title={kind === "width" ? "Default curve width" : "Vector label style"}
    initial={kind === "width" ? defaults.curveWidth : defaults.vectorStyle} onSubmit={onSubmit} />;
}

export function CurvePresentationDialog({ presentation, imported, colorIndex, count, onSubmit, analog, shiftEnabled, members, ...common }: Common & { analog: boolean; shiftEnabled: boolean; members?: string[]; presentation: CurvePresentation; imported: boolean; colorIndex: number; count: number; onSubmit: (value: CurvePresentation) => Promise<void> })
{
  return <PresentationEditor {...common} key={colorIndex} title="Curve properties" className="curve-properties"
    initial={presentation} options={{ kind: "curve", imported, count, analog, shiftEnabled, members }}
    colorIndex={colorIndex} onSubmit={onSubmit} />;
}

export function PenFields({ pen, colorIndex, onChange }: { pen: PlotPen; colorIndex: number; onChange: (change: Partial<PlotPen>) => void })
{
  const { theme, probe } = useThemePen(colorIndex);
  return <>{probe}<Rsx<{ PenEvent: Partial<PlotPen> }> view="ResultPenFields"
    snapshot={{ pen, theme }} send={message => onChange(message.PenEvent)} /></>;
}
