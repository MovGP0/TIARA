import { useId } from "react";
import type { KeyboardEventHandler, ReactNode } from "react";
import { handleHelpKey, trapFocus, useModal } from "./modal";

interface Props
{
  title: string; children: ReactNode; busy: boolean; error: string;
  onSubmit: () => void; onCancel: () => void; onHelp?: () => void; helpAvailable: boolean;
  initialFocus?: string;
  submitLabel?: string;
  cancelLabel?: string;
  submitDisabled?: boolean;
  actions?: ReactNode;
  showHelp?: boolean;
  className?: string;
  onKeyDown?: KeyboardEventHandler<HTMLDialogElement>;
}

export function Dialog({ title, children, busy, error, onSubmit, onCancel, onHelp, helpAvailable, initialFocus, submitLabel = "OK", cancelLabel = "Cancel", submitDisabled = false, actions, showHelp = true, className = "", onKeyDown }: Props)
{
  const ref = useModal(initialFocus);
  const id = useId();
  return <dialog ref={ref} className={`workbench-dialog ${className}`} aria-labelledby={`${id}-title`} aria-busy={busy} aria-modal="true" tabIndex={-1}
    onCancel={(event) => { event.preventDefault(); if (!busy) { onCancel(); } }}
    onKeyDown={(event) =>
    {
      onKeyDown?.(event);
      event.stopPropagation();
      trapFocus(event, ref.current!);
      if (showHelp) { handleHelpKey(event, !busy && helpAvailable ? onHelp : undefined); }
      if (event.key === "F5" || ((event.ctrlKey || event.metaKey) && ["n", "o", "s"].includes(event.key.toLowerCase()))) { event.preventDefault(); }
    }}>
    <form onSubmit={(event) => { event.preventDefault(); if (!busy && !submitDisabled) { onSubmit(); } }}>
      <header><h2 id={`${id}-title`}>{title}</h2><button type="button" aria-label={`Close ${title}`} disabled={busy} onClick={onCancel}>×</button></header>
      <fieldset className="dialog-fields" disabled={busy}>{children}</fieldset>
      {error && <p className="dialog-error" role="alert">{error}</p>}
      <footer>{showHelp && <button type="button" disabled={busy || !helpAvailable || !onHelp} title={helpAvailable && onHelp ? "Open the TIARA wiki (F1)" : "Help is unavailable."} onClick={onHelp}>Help</button>}
        <span className="toolbar-spacer" />{actions}<button type="button" disabled={busy} onClick={onCancel}>{cancelLabel}</button><button type="submit" className="primary" disabled={busy || submitDisabled}>{busy ? "Running…" : submitLabel}</button></footer>
    </form>
  </dialog>;
}
