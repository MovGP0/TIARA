import { Rsx } from "../instruments/Rsx";
import { useState } from "react";
import type { ExamAction, ExamManagerState } from "../types";
import { Dialog } from "../shared/Dialog";

export type Editor =
  | { kind: "answer"; index: number | null }
  | { kind: "hint"; index: number | null; insert: boolean }
  | { kind: "fault"; id: number }
  | { kind: "delete" };

interface Props
{
  editor: Editor;
  state: ExamManagerState;
  part?: { label: string; value: string };
  busy: boolean;
  error: string;
  submit: (action: ExamAction) => void;
  cancel: () => void;
}

interface DraftResponse { title: string; problem: string; action: ExamAction | null }

export function ExamEditor(props: Props)
{
  return <Fields key={JSON.stringify(props.editor)} {...props} />;
}

function Fields({ editor, state, part, busy, error, submit, cancel }: Props)
{
  const [token] = useState(state.token);
  const [draft, update] = useState<DraftResponse>();
  const stale = state.token !== token;
  return <Dialog title={draft?.title ?? "Exam editor"} className="exam-editor" busy={busy}
    error={stale ? "The circuit changed. Cancel and reopen this editor." : draft?.problem || error}
    submitLabel={editor.kind === "delete" ? "Delete version" : "OK"}
    submitDisabled={stale || !draft?.action} initialFocus={editor.kind === "delete" ? "footer button" : "textarea, input"}
    showHelp={false} helpAvailable={false} onSubmit={() => { if (draft?.action) { submit(draft.action); } }} onCancel={cancel}>
    <Rsx<DraftResponse> view="ExamEditor" snapshot={{ editor, state, part }} send={update} />
  </Dialog>;
}
