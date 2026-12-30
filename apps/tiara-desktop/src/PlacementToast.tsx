import { useEffect, useRef } from "react";
import { Icon } from "./Icon";
import "./placementToast.css";

// Only placement conflicts are transient. Keep file, solver and other
// diagnostics in the persistent message panel.
export function placementConflict(reason: string): boolean
{
  return /would overlap|no clear space for (?:the )?paste|inside another component/i.test(reason);
}

export function PlacementToast({ message, dismiss }: { message: string; dismiss: () => void })
{
  const close = useRef(dismiss);
  useEffect(() => { close.current = dismiss; }, [dismiss]);
  useEffect(() =>
  {
    const timer = window.setTimeout(() => close.current(), 5500);
    return () => window.clearTimeout(timer);
  }, [message]);
  return <div className="placement-toast" role="alert">
    <span aria-hidden="true" className="placement-toast-mark">!</span>
    <span>{message}</span>
    <button type="button" aria-label="Dismiss collision warning" onClick={dismiss}><Icon name="close" /></button>
  </div>;
}
