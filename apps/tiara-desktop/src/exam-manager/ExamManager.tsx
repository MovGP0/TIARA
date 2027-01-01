import { useRef, useState } from "react";
import type { ExamAction, ExamManagerState, Snapshot } from "../types";
import { Rsx } from "../instruments/Rsx";
import { Icon } from "../Icon";
import { readFaultMapping, type FaultMapping } from "../bridge";
import { ExamEditor, type Editor } from "./ExamEditor";
import { FaultMappingDialog } from "./FaultMappingDialog";
import "./exam-manager.css";

type Tool = "insert" | "revert" | null;
interface Props
{
  owner?: string;
  state: ExamManagerState;
  parts: Snapshot["parts"];
  busy: boolean;
  run: (action: ExamAction) => Promise<void>;
  tool: Tool;
  arm: (tool: Tool) => void;
  target: number | null;
  clearTarget: () => void;
  openLessons: () => void;
}

type Command =
  | { type: "RunCommand"; action: ExamAction }
  | { type: "EditCommand"; editor: Editor }
  | { type: "ArmCommand"; tool: Tool }
  | { type: "FocusCommand"; id: string }
  | { type: "MappingCommand" | "LessonsCommand" };

export function ExamManager({ owner, state, parts, busy, run, tool, arm, target, clearTarget, openLessons }: Props)
{
  const [response, acknowledge] = useState<{ sequence: number; action: ExamAction; answers: number; hints: number }>();
  const [draft, setDraft] = useState<Editor>();
  const [reading, setReading] = useState(false);
  const [mapping, setMapping] = useState<{ token: string; version: number; info: FaultMapping }>();
  const [error, setError] = useState("");
  const pending = useRef(false);
  const editor: Editor | undefined = target === null ? draft : { kind: "fault", id: target };
  function reset()
  {
    setError("");
    setDraft(undefined);
    setMapping(undefined);
    clearTarget();
    arm(null);
  }

  function edit(next: Editor)
  {
    reset();
    setDraft(next);
  }

  async function openMapping()
  {
    if (!owner || busy || pending.current) { return; }
    reset();
    pending.current = true;
    setReading(true);
    try
    {
      const info = await readFaultMapping(owner, state.token);
      setMapping({ token: state.token, version: state.version, info });
    }
    catch (why) { setError(String(why)); }
    finally { pending.current = false; setReading(false); }
  }

  async function send(action: ExamAction)
  {
    if (busy || pending.current) { return; }
    pending.current = true;
    setError("");
    try
    {
      await run(action);
      reset();
      acknowledge(previous => ({
        sequence: (previous?.sequence ?? 0) + 1, action, answers: state.answers.length, hints: state.hints.length,
      }));
    }
    catch (why) { setError(String(why)); }
    finally { pending.current = false; }
  }

  function dispatch(command: Command)
  {
    switch (command.type)
    {
      case "RunCommand": void send(command.action); break;
      case "EditCommand": edit(command.editor); break;
      case "ArmCommand": setError(""); arm(command.tool); break;
      case "FocusCommand": document.getElementById(command.id)?.focus(); break;
      case "MappingCommand": void openMapping(); break;
      case "LessonsCommand": openLessons(); break;
    }
  }

  return <div style={{ display: "contents" }} onKeyDown={event =>
  {
    if (event.key === "Escape" && tool) { arm(null); }
    // Keep panel keystrokes out of the parent schematic's React shortcuts.
    if (!event.ctrlKey && !event.metaKey && !event.altKey && event.key !== "F1") { event.stopPropagation(); }
  }}>
    <Rsx view="ExamManager" send={dispatch} snapshot={{
      state, parts: parts.map(({ id, label, value }) => ({ id, label, value })),
      busy, reading, tool, hasOwner: !!owner, error: editor || mapping ? "" : error, response,
    }} slots={{
      close: <Icon name="close" />,
      run: <Icon name="run" />,
      mapping: mapping && <FaultMappingDialog version={mapping.version} info={mapping.info} stale={mapping.token !== state.token}
        busy={busy} error={error} submit={send} cancel={reset} />,
      editor: editor && <ExamEditor editor={editor} state={state}
        part={editor.kind === "fault" ? parts.find(part => part.id === editor.id) : undefined}
        busy={busy} error={error} submit={send} cancel={reset} />,
    }} />
  </div>;
}
