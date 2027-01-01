import { useEffect, useState } from "react";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import type { Snapshot } from "../types";
import { LessonCircuit, Replacement } from "./LessonCircuit";
import { StudentInterpreter } from "./StudentInterpreter";
import type { Send } from "./Lessons";
import type { Answer, LessonAction, StudentView } from "./types";
import { duration } from "./Results";

function Timer({ elapsed }: { elapsed: number })
{
  const [seconds, setSeconds] = useState(elapsed);
  useEffect(() =>
  {
    const start = performance.now();
    const tick = () => setSeconds(elapsed + Math.floor((performance.now() - start) / 1000));
    tick();
    const timer = window.setInterval(tick, 1000);
    return () => window.clearInterval(timer);
  }, [elapsed]);
  return <span role="timer" aria-label="Time elapsed">{duration(seconds)}</span>;
}

interface Props
{
  view: StudentView; sheet: Snapshot; measurements?: string; elapsed: number; send: Send; finish: () => void; supervise: () => void;
}

export function Student({ view, sheet, measurements, elapsed, send, finish, supervise }: Props)
{
  const { current, kind, troubleshooting } = view;
  const [programs, setPrograms] = useState<Record<number, string>>({});
  const [response, setResponse] = useState<{ sequence: number; task: number; answer?: Answer }>();
  const [confirmation, setConfirmation] = useState<Extract<LessonAction, { type: "reveal" }>>();

  function changeAnswer(answer?: Answer)
  {
    setResponse(previous => ({ sequence: (previous?.sequence ?? 0) + 1, task: current, answer }));
  }

  type StudentCommand =
    | { type: "FinishCommand" | "SuperviseCommand" }
    | { type: "ConfirmCommand"; action: Extract<LessonAction, { type: "reveal" }> }
    | { type: "LessonCommand"; action: LessonAction };

  function dispatch(command: StudentCommand)
  {
    switch (command.type)
    {
      case "FinishCommand": finish(); break;
      case "SuperviseCommand": supervise(); break;
      case "ConfirmCommand": setConfirmation(command.action); break;
      case "LessonCommand":
        send(command.action, command.action.type === "submit" ? () => changeAnswer() : undefined);
        break;
    }
  }

  return <Rsx view="Student" send={dispatch} snapshot={{
    view, measurements, response, parts: sheet.parts.map(({ id, label }) => ({ id, label })),
  }} slots={{
    timer: <Timer elapsed={elapsed} />,
    circuit: <LessonCircuit key={current} sheet={sheet} editing={!!troubleshooting?.editing} send={send} />,
    interpreter: (kind === "dc" || kind === "ac") && <StudentInterpreter key={current} kind={kind}
      source={programs[current] ?? ""} change={source => setPrograms(previous => ({ ...previous, [current]: source }))}
      send={send} changeAnswer={changeAnswer} />,
    replacement: troubleshooting?.editing && <Replacement key={current} sheet={sheet} send={send}
      candidates={view.candidates} replacements={troubleshooting.replacements} />,
    confirmation: confirmation && <Dialog title="Open hint?" onCancel={() => setConfirmation(undefined)}
      onSubmit={() => { setConfirmation(undefined); send(confirmation); }}
      submitLabel="Open hint" initialFocus="footer button" busy={false} error="" showHelp={false} helpAvailable={false}>
      <p>This will deduct {view.nextPenalty}% of this task’s points. You can read the hint again for free.</p>
    </Dialog>,
  }} />;
}
