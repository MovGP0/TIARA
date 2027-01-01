import { Icon } from "../Icon";
import { Rsx } from "../instruments/Rsx";
import type { Send } from "./Lessons";
import type { LessonState, TaskSet } from "./types";

interface Props
{
  state: LessonState;
  draft: TaskSet;
  dirty: boolean;
  send: Send;
  request: (type: "close" | "load" | "reset") => void;
  change: (draft: TaskSet) => void;
  start: () => void;
}

type AuthorCommand = "close" | "load" | "reset" | "browse" | "start" | { change: TaskSet } | { save: TaskSet };

export function Author({ state, draft, dirty, send, request, change, start }: Props)
{
  function command(action: AuthorCommand)
  {
    if (typeof action === "string")
    {
      if (action === "start") return start();
      if (action === "browse") return send({ type: "browse" });
      return request(action);
    }
    if ("change" in action) return change(action.change);
    send({ type: "save", set: action.save });
  }

  return <Rsx view="LessonAuthor" send={command}
    snapshot={{ token: state.token, folder: state.folder, picked: state.picked, draft, dirty }}
    slots={{
      open: <Icon name="open" />, save: <Icon name="save" />,
      library: <Icon name="library" />, run: <Icon name="run" />,
    }} />;
}
