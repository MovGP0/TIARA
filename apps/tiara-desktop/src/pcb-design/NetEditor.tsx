import { Rsx } from "../instruments/Rsx";
import { trapFocus, useModal } from "../shared/modal";
import type { Rules, Track } from "./types";
import "./net-editor.css";

interface Props
{
  rules: Rules;
  nets: string[];
  tracks: Track[];
  busy: boolean;
  error: string;
  cancel: () => void;
  apply: (rules: Rules, resize: boolean) => void;
}

type NetCommand = "Cancel" | { Apply: { rules: Rules; resize: boolean } };

export function NetEditor({ rules, nets, tracks, busy, error, cancel, apply }: Props)
{
  const ref = useModal('[aria-label="Track width"]');
  function send(command: NetCommand)
  {
    if (busy) { return; }
    if (command === "Cancel") { cancel(); }
    else { apply(command.Apply.rules, command.Apply.resize); }
  }
  return <dialog ref={ref} className="workbench-dialog pcb-net-editor" aria-label="Net Editor"
    aria-busy={busy} aria-modal="true" tabIndex={-1}
    onCancel={event => { event.preventDefault(); send("Cancel"); }}
    onFocus={event => {
      if (event.target instanceof HTMLInputElement && event.target.closest(".net-classes") && event.target.type === "text") {
        event.target.select();
      }
    }}
    onKeyDown={event => {
      event.stopPropagation();
      trapFocus(event, event.currentTarget);
      if (event.key === "Escape") {
        event.preventDefault();
        if (!event.repeat) { send("Cancel"); }
      }
      if (event.key === "F4" || event.key === "F5" ||
        (event.ctrlKey || event.metaKey) && ["n", "o", "s", "p"].includes(event.key.toLowerCase())) {
        event.preventDefault();
      }
    }}>
    <Rsx view="NetEditor" snapshot={{ rules, nets, layers: tracks.map(track => track.layer), busy, error }} send={send} />
  </dialog>;
}
