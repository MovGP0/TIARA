import { useEffect, useId, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import { parseQuantity, quantity } from "./units";
import "./controls.css";

interface DialProps
{
  label: string;
  unit: string;
  value: number;
  min: number;
  max: number;
  coarse: number;
  fine: number;
  /** Positive scales can span many decades. Use a ratio per detent. */
  logarithmic?: boolean;
  disabled?: boolean;
  linked?: boolean;
  hasPendingEdit?: () => boolean;
  onChange: (value: number) => void;
}

interface Drag
{
  id: number;
  start: number;
  x: number;
  y: number;
  moved: boolean;
}

export function Dial({ label, unit, value, min, max, coarse, fine, logarithmic, disabled, linked, hasPendingEdit, onChange }: DialProps)
{
  const id = useId();
  const dial = useRef<HTMLDivElement>(null);
  const drag = useRef<Drag | null>(null);
  const [precise, toggle] = useState(false);
  const [draft, setDraft] = useState<string | null>(null);
  const [error, setError] = useState(false);
  const step = precise ? fine : coarse;
  const text = quantity(value, unit);
  const fraction = logarithmic ? (Math.log(value) - Math.log(min)) / (Math.log(max) - Math.log(min))
    : (value - min) / (max - min);

  function adjust(start: number, steps: number, increment = step)
  {
    const adjusted = logarithmic ? start * increment ** steps : start + steps * increment;
    const next = Math.min(max, Math.max(min, Number(adjusted.toPrecision(14))));
    setDraft(null);
    setError(false);
    // A linked dial can be awaiting a change from the other channel.
    if (next !== value || hasPendingEdit?.()) { onChange(next); }
  }

  useEffect(() =>
  {
    const element = dial.current;
    if (!element || disabled) { return; }
    function wheel(event: WheelEvent)
    {
      if (document.activeElement !== element || event.ctrlKey || !event.deltaY) { return; }
      event.preventDefault();
      adjust(value, -Math.sign(event.deltaY));
    }
    element.addEventListener("wheel", wheel, { passive: false });
    return () => element.removeEventListener("wheel", wheel);
  });

  function key(event: KeyboardEvent)
  {
    if (disabled) { return; }
    switch (event.key)
    {
      case "ArrowUp": case "ArrowRight": adjust(value, 1); break;
      case "ArrowDown": case "ArrowLeft": adjust(value, -1); break;
      case "PageUp": adjust(value, 1, coarse); break;
      case "PageDown": adjust(value, -1, coarse); break;
      case "Home": adjust(min, 0); break;
      case "End": adjust(max, 0); break;
      case " ": case "Enter": if (!event.repeat) { toggle(!precise); } break;
      default: return;
    }
    event.preventDefault();
    event.stopPropagation();
  }

  function commit()
  {
    if (disabled || draft === null) { return; }
    const next = parseQuantity(draft, unit);
    if (next === undefined || next < min || next > max)
    {
      setError(true);
      return;
    }
    adjust(next, 0);
  }

  return <div className="vi-dial">
    <div className="vi-entry">
      <label htmlFor={id}>{linked && <span aria-hidden="true" className="vi-linked">*</span>}{label}</label>
      <input id={id} type="text" spellCheck={false} value={draft ?? text} disabled={disabled}
        aria-invalid={error} aria-describedby={error ? id + "-error" : undefined}
        onFocus={event => event.target.select()} onBlur={commit}
        onInput={event => { setDraft(event.currentTarget.value); setError(false); }}
        onKeyDown={event =>
        {
          if (event.key === "Escape") { setDraft(null); setError(false); }
          else if (event.key === "Enter") { commit(); }
          else { return; }
          event.preventDefault();
          event.stopPropagation();
        }} />
      {error && <span role="alert" id={id + "-error"}>Enter {quantity(min, unit)} to {quantity(max, unit)}.</span>}
    </div>
    <div className="vi-adjust">
      <div className="vi-knob" ref={dial} role="slider" aria-label={label} tabIndex={disabled ? -1 : 0}
        aria-disabled={disabled} aria-valuemin={min} aria-valuemax={max} aria-valuenow={value}
        aria-valuetext={text} aria-describedby={id + "-help"} onKeyDown={key}
        title="Drag up or down to adjust. Press to change step size."
        onPointerDown={event =>
        {
          if (disabled || event.button !== 0 || drag.current) { return; }
          event.currentTarget.focus();
          event.currentTarget.setPointerCapture(event.pointerId);
          drag.current = { id: event.pointerId, start: value, x: event.clientX, y: event.clientY, moved: false };
        }}
        onPointerMove={event =>
        {
          const current = drag.current;
          if (disabled || current?.id !== event.pointerId) { return; }
          const steps = Math.trunc((current.y - event.clientY + event.clientX - current.x) / 6);
          if (!steps && !current.moved) { return; }
          current.moved = true;
          adjust(current.start, steps);
        }}
        onPointerUp={event =>
        {
          if (drag.current?.id !== event.pointerId) { return; }
          if (!disabled && !drag.current.moved) { toggle(!precise); }
          drag.current = null;
        }}
        onLostPointerCapture={() => { drag.current = null; }}>
        <span style={{ transform: "rotate(" + (270 * fraction - 135) + "deg)" }} />
      </div>
      <span id={id + "-help"}>{precise ? "Fine" : "Coarse"} · {logarithmic ? "×" + step : quantity(step, unit)}
        <span className="vi-sr">. Press Space to switch step size.</span>
      </span>
    </div>
  </div>;
}
