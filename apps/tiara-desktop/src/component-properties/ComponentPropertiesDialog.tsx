import { useId, useRef, useState } from "react";
import { Dialog } from "../shared/Dialog";
import { parameterHeadings } from "../bill-of-materials/types";
import { openPsgFile, savePsgFile } from "../bridge";
import type { ComponentProperties, GeneratorSignal, PulseDraft, PulseRow, StorageStartup } from "../types";
import { logicDisplay, pulseLevels } from "../pulseLevels";
import { SignalEditorDialog } from "./SignalEditorDialog";
import { DraftSourceEditor } from "./DraftSourceEditor";
import { Rsx } from "../instruments/Rsx";
import { draftRail, railSuggestions } from "../draftSymbols";

interface Props
{
  properties: ComponentProperties; busy: boolean; helpAvailable: boolean;
  onSubmit: (label: string, value: string, signal?: GeneratorSignal, startup?: StorageStartup, pulse?: PulseDraft,
    switchHigh?: boolean, speakerIo?: ComponentProperties["speaker_io"], fault?: ComponentProperties["fault"],
    bomParameters?: ComponentProperties["bom_parameters"], moduleName?: string) => Promise<string | null>;
  onCancel: () => void; onHelp: () => void;
}

type Changes = {
  label: string; value: string; signal?: GeneratorSignal; startup?: StorageStartup; pulse?: PulseDraft;
  switchHigh?: boolean; speakerIo?: ComponentProperties["speaker_io"]; fault?: ComponentProperties["fault"];
  bomParameters?: ComponentProperties["bom_parameters"]; moduleName?: string;
};
type PulseFile = { name: string; rows: PulseRow[] };
type NestedCommand = { Signal: { signal: GeneratorSignal; bias: string; unit: "V" | "A" } }
  | { Draft: { value: string; unit: "V" | "A" } };
type PropertyCommand = NestedCommand | { Changed: { focus: number | null } } | { Submit: Changes }
  | { Error: string } | "Load" | { Save: PulseRow[] };
type PropertyEvent = "Submit" | { Signal: GeneratorSignal } | { Draft: string }
  | { Loaded: PulseFile } | { Saved: string };
const levels = pulseLevels.map(level => [level, logicDisplay[level].option]);

export function ComponentPropertiesDialog(props: Props) {
  return <Editor key={props.properties.session} {...props} />;
}

function Editor({ properties, busy, helpAvailable, onSubmit, onCancel, onHelp }: Props) {
  const hint = useId();
  const host = useRef<HTMLDivElement>(null);
  const [event, setEvent] = useState<[number, PropertyEvent]>();
  const [nested, setNested] = useState<NestedCommand>();
  const [choosing, setChoosing] = useState(false);
  const [error, setError] = useState("");
  const rail = properties.value_editor?.kind === "plain" ? draftRail(properties.part) : undefined;
  const { session } = properties;
  const dispatch = (action: PropertyEvent) => setEvent(previous => [(previous?.[0] ?? 0) + 1, action]);
  const close = () => setNested(undefined);

  async function send(command: PropertyCommand) {
    if (command === "Load" || "Save" in command) {
      if (busy || choosing) return;
      setChoosing(true);
      try {
        if (command === "Load") {
          const loaded = await openPsgFile(session);
          if (loaded) dispatch({ Loaded: loaded });
        } else {
          const saved = await savePsgFile(session, command.Save);
          if (saved) dispatch({ Saved: saved });
        }
      } catch (reason) { setError(String(reason)); }
      finally { setChoosing(false); }
    } else if ("Submit" in command) {
      const c = command.Submit;
      const why = await onSubmit(c.label, c.value, c.signal, c.startup, c.pulse, c.switchHigh,
        c.speakerIo, c.fault, c.bomParameters, c.moduleName);
      if (why) setError(why);
    } else if ("Changed" in command) {
      setError("");
      const { focus } = command.Changed;
      if (focus !== null) requestAnimationFrame(() =>
        host.current?.querySelector("tbody")?.rows[focus]?.querySelector<HTMLElement>("input:not([readonly]), select")?.focus());
    } else if ("Error" in command) setError(command.Error);
    else setNested(command);
  }

  return <>
    <Dialog title={`Properties of ${rail?.name ?? properties.part.kind}`} busy={busy || choosing}
      error={error} onCancel={onCancel} onHelp={onHelp} helpAvailable={helpAvailable} onSubmit={() => dispatch("Submit")}>
      <div ref={host} style={{ display: "contents" }}>
        <Rsx view="ComponentValues" snapshot={{ properties, hint, levels, event,
          headings: parameterHeadings(properties.bom_headings),
          rail: rail && { ...rail, list: hint + "-rail", suggestions: railSuggestions, dialog: true },
        }} send={send} />
      </div>
    </Dialog>
    {nested && "Draft" in nested && <DraftSourceEditor session={session} {...nested.Draft}
      helpAvailable={helpAvailable} onHelp={onHelp} onCancel={close}
      onAccept={edited => { dispatch({ Draft: edited }); close(); }} />}
    {nested && "Signal" in nested && <SignalEditorDialog session={session} initial={nested.Signal.signal}
      unit={nested.Signal.unit} bias={nested.Signal.bias} helpAvailable={helpAvailable} onHelp={onHelp} onCancel={close}
      onAccept={edited => { dispatch({ Signal: edited }); close(); }} />}
  </>;
}
