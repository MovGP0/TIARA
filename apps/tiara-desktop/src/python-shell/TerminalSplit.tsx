import { type ReactNode } from "react";

export function TerminalSplit({ children, expanded, height, onResize }: {
  children: ReactNode; expanded: boolean; height: number; onResize: (value: number) => void;
})
{
  function resize(value: number) { onResize(Math.max(15, Math.min(75, Math.round(value)))); }
  return <>
    {expanded && <div role="separator" aria-label="Resize terminal" tabIndex={0} aria-orientation="horizontal"
      aria-valuenow={height} aria-valuemin={15} aria-valuemax={75} aria-valuetext={height + "%"} className="py-divider"
      onPointerDown={event => {
        if (event.button !== 0) { return; }
        event.preventDefault();
        event.currentTarget.setPointerCapture(event.pointerId);
      }}
      onPointerMove={event => {
        if (!event.currentTarget.hasPointerCapture(event.pointerId)) { return; }
        const rect = event.currentTarget.parentElement!.getBoundingClientRect();
        resize((rect.bottom - event.clientY) * 100 / rect.height);
      }}
      onKeyDown={event => {
        if (event.key !== "ArrowUp" && event.key !== "ArrowDown") { return; }
        event.preventDefault();
        resize(height + (event.key === "ArrowUp" ? 5 : -5));
      }} />}
    <section className="py-panel" aria-label="Terminal panel" style={{ height: expanded ? height + "%" : "auto" }}>
      {children}
    </section>
  </>;
}
