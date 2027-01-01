import { useId, useLayoutEffect, useRef, useState } from "react";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import type { Snapshot } from "../types";
import { serviceNames } from "./services";
import type { HardwareAction, HardwareInfo, MeasurementAction, MeasurementReply } from "./types";
import "./measurement-options.css";

interface Props
{
  owner: string;
  onAction: (action: MeasurementAction) => Promise<MeasurementReply>;
  onHardware: (action: HardwareAction) => Promise<HardwareInfo>;
  onHardwareInfo: (info: HardwareInfo | null | undefined, disabled: boolean) => void;
  onClose: (snapshot?: Snapshot) => void;
}

type Message =
  | { MeasurementQuery: MeasurementAction | HardwareAction }
  | { HardwareEvent: HardwareInfo }
  | { PreferenceEvent: boolean }
  | { EmptyEvent: boolean }
  | { CloseCommand: boolean }
  | { HelpEvent: boolean }
  | { ErrorEvent: string };

interface Reply {
  sequence: number;
  kind: MeasurementAction["type"] | "hardware";
  result: unknown;
  error?: string;
}

export function MeasurementOptionsDialog(props: Props)
{
  return <Options key={props.owner} {...props} />;
}

function Options({ owner, onAction, onHardware, onHardwareInfo, onClose }: Props)
{
  const id = useId();
  const [hardware, setHardware] = useState(false);
  const [ready, setReady] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [expanded, setExpanded] = useState(false);
  const [help, setHelp] = useState<{ sequence: number; toggle: boolean }>();
  const [submit, setSubmit] = useState(0);
  const [reply, setReply] = useState<Reply>();
  const running = useRef(false);
  const documentReply = useRef<Snapshot | null>(null);
  const live = useRef(false);
  useLayoutEffect(() => {
    live.current = true;
    return () => { live.current = false; };
  }, []);

  async function act(action: MeasurementAction | HardwareAction)
  {
    if (!live.current || running.current) { return; }
    running.current = true;
    setError("");
    setBusy(action.type !== "read");
    let kind: Reply["kind"] = "hardware";
    let result: unknown = null;
    let error: string | undefined;
    try {
      if (action.type === "read" || action.type === "setup" || action.type === "apply") {
        kind = action.type;
        const { document, ...values } = await onAction(action);
        documentReply.current = document;
        result = { ...values, documentOwner: document?.interactiveOwner };
      } else {
        result = await onHardware(action);
      }
    } catch (reason) { error = reason instanceof Error ? reason.message : String(reason); }
    if (live.current) {
      setReply(previous => ({ sequence: (previous?.sequence ?? 0) + 1, kind, result, error }));
    }
  }

  function dispatch(message: Message)
  {
    if (!live.current) { return; }
    if ("MeasurementQuery" in message) { void act(message.MeasurementQuery); return; }
    if ("CloseCommand" in message) { onClose(message.CloseCommand ? documentReply.current ?? undefined : undefined); return; }
    if ("HelpEvent" in message) {
      setExpanded(message.HelpEvent);
      if (message.HelpEvent) {
        requestAnimationFrame(() => document.getElementById(id + "-help")?.scrollIntoView({ block: "nearest" }));
      }
      return;
    }
    running.current = false;
    setBusy(false);
    if ("PreferenceEvent" in message) {
      setReady(true);
      onHardwareInfo(undefined, message.PreferenceEvent);
    } else if ("EmptyEvent" in message) {
      onHardwareInfo(null, message.EmptyEvent);
    } else if ("HardwareEvent" in message) {
      setHardware(true);
      onHardwareInfo(message.HardwareEvent, false);
    } else {
      setError(message.ErrorEvent);
    }
  }

  function showHelp(toggle: boolean) {
    setHelp(previous => ({ sequence: (previous?.sequence ?? 0) + 1, toggle }));
  }

  return <Dialog title="T&M Options" className={hardware ? "measurement-options with-hardware" : "measurement-options"}
    busy={busy} error={error} onCancel={() => onClose()} onSubmit={() => setSubmit(value => value + 1)}
    submitDisabled={!ready} showHelp={false} helpAvailable={false}
    onKeyDown={event => {
      if (event.key === "F1") { event.preventDefault(); showHelp(false); }
    }}
    actions={<button type="button" aria-expanded={expanded} aria-controls={id + "-help"}
      onClick={() => showHelp(true)} disabled={busy}>Help</button>}>
    <Rsx<Message> view="MeasurementOptionsDialog" send={dispatch}
      snapshot={{ id, owner, services: serviceNames, submit, help, reply, busy }} />
  </Dialog>;
}
