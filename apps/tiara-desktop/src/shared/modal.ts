import { useLayoutEffect, useRef } from "react";
import type { KeyboardEvent } from "react";

/** Consume a plain F1 only once, leaving modified shortcuts to the host. */
export function handleHelpKey(event: KeyboardEvent, help?: () => void)
{
  if (event.defaultPrevented || event.key !== "F1" || event.ctrlKey || event.metaKey ||
    event.altKey || event.shiftKey || event.nativeEvent.isComposing) { return; }
  event.preventDefault();
  if (!event.repeat) { help?.(); }
}

export function useModal(initialFocus = 'input:not([type="radio"]):not([type="checkbox"]), select')
{
  const ref = useRef<HTMLDialogElement>(null);
  useLayoutEffect(() =>
  {
    const previous = document.activeElement as HTMLElement | null;
    const dialog = ref.current!;
    dialog.showModal();
    (dialog.querySelector<HTMLElement>(initialFocus) ?? dialog.querySelector<HTMLElement>('input[type="radio"]') ?? dialog.querySelector<HTMLElement>("button"))?.focus();
    return () => { dialog.close(); previous?.focus(); };
  }, []);
  return ref;
}

export function trapFocus(event: KeyboardEvent, dialog: HTMLDialogElement)
{
  if (event.key !== "Tab") { return; }
  const controls = [...dialog.querySelectorAll<HTMLElement>('button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex="0"]')].filter((element) => element.getClientRects().length > 0);
  const first = controls[0]; const last = controls.at(-1);
  if (!first) { event.preventDefault(); dialog.focus(); }
  else if (event.shiftKey && document.activeElement === first) { event.preventDefault(); last?.focus(); }
  else if (!event.shiftKey && (document.activeElement === last || document.activeElement === dialog)) { event.preventDefault(); first.focus(); }
}
