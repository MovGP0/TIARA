import { useEffect, useId, useRef, useState } from "react";
import { Rsx } from "../instruments/Rsx";
import type { ExplorerAction, ExplorerInfo, ExplorerReply } from "./types";
import "./component-explorer.css";

interface Props
{
  initial: ExplorerInfo;
  activation: number;
  revision: string;
  blocked: boolean;
  onAction: (action: ExplorerAction) => Promise<ExplorerReply>;
  onClose: () => void;
  onFocusSheet: () => void;
}

type Command =
  | { type: "RequestCommand"; action: ExplorerAction; id: number }
  | { type: "FocusSheetCommand" };

interface Response { info: ExplorerInfo; response: number; reveal: boolean; error?: string }

export function ComponentExplorerWindow({ initial, activation, revision, blocked, onAction, onClose, onFocusSheet }: Props)
{
  const title = useId();
  const panel = useRef<HTMLDivElement>(null);
  const [reply, setReply] = useState<Response>({ info: initial, response: 0, reveal: false });
  // The revision contains the full sheet. Only its changes matter to the request queue.
  const [change, setChange] = useState(0);
  const previous = useRef(revision);
  useEffect(() => {
    if (previous.current !== revision) {
      previous.current = revision;
      setChange(value => value + 1);
    }
  }, [revision]);

  async function request(action: ExplorerAction, response: number)
  {
    try {
      const result = await onAction(action);
      if (!panel.current) { return; }
      if (!result.info) { onClose(); return; }
      setReply({ info: result.info, response, reveal: !!result.document });
    } catch (reason) {
      if (!panel.current) { return; }
      if (action.type === "close") { onClose(); return; }
      setReply(current => ({ info: current.info, response, reveal: false, error: String(reason) }));
    }
  }

  function dispatch(command: Command) {
    if (!panel.current) return;
    if (command.type === "FocusSheetCommand") onFocusSheet();
    else void request(command.action, command.id);
  }

  return <div ref={panel} style={{ display: "contents" }}>
    <Rsx view="ComponentExplorerWindow" send={dispatch} snapshot={{
      ...reply, blocked, activation, revision: change, title,
    }} />
  </div>;
}
