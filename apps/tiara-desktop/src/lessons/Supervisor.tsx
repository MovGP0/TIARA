import { useState } from "react";
import { Icon } from "../Icon";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import type { Send } from "./Lessons";
import type { LessonAction, Roster } from "./types";
import "./supervisor.css";

type Confirmation = {
  type: "ConfirmCommand"; title: string; label: string; message: string; action: LessonAction;
};
type SupervisorCommand = Confirmation | { type: "LessonCommand"; action: LessonAction };

export function Supervisor({ roster, send }: { roster: Roster; send: Send })
{
  const [confirmation, confirm] = useState<Confirmation>();
  const [response, acknowledge] = useState<{ sequence: number; action: LessonAction }>();

  function run(action: LessonAction)
  {
    send(action, () => acknowledge(previous => ({ sequence: (previous?.sequence ?? 0) + 1, action })));
  }

  function dispatch(command: SupervisorCommand)
  {
    if (command.type === "ConfirmCommand") { confirm(command); }
    else { run(command.action); }
  }

  return <Rsx view="LessonSupervisor" snapshot={{ roster, response }} send={dispatch} slots={{
    run: <Icon name="run" />,
    CSV: <Icon name="save" />,
    JSON: <Icon name="save" />,
    confirmation: confirmation && <Dialog title={confirmation.title} submitLabel={confirmation.label}
      busy={false} showHelp={false} helpAvailable={false} error="" initialFocus="footer button"
      onCancel={() => confirm(undefined)} onSubmit={() => { confirm(undefined); run(confirmation.action); }}>
      <p>{confirmation.message}</p>
    </Dialog>,
  }} />;
}
