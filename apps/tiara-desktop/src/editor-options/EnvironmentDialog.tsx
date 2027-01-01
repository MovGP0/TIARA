import { useEffect, useId, useRef, useState } from "react";
import { editorFolderAction, readEditorFolders, type EditorFolder } from "../bridge";
import { Icon } from "../Icon";
import { Rsx } from "../instruments/Rsx";
import { trapFocus, useModal } from "../shared/modal";
import "./environment.css";

type FolderCommand = "Close" | { Focus: EditorFolder } | { Act: { folder: EditorFolder; action: "open" | "copy" } };

export function EnvironmentDialog({ onClose }: { onClose: () => void })
{
  const title = useId();
  const dialog = useModal("footer button");
  const pending = useRef(false);
  const [paths, setPaths] = useState<Record<EditorFolder, string> | null>(null);
  const [error, setError] = useState("");
  const [completed, setCompleted] = useState<"open" | "copy">();

  useEffect(() => {
    let current = true;
    void readEditorFolders().then(value => { if (current) { setPaths(value); } })
      .catch(reason => { if (current) { setError(String(reason)); } });
    return () => { current = false; };
  }, []);

  const [busy, setBusy] = useState(false);
  async function send(command: FolderCommand)
  {
    if (command === "Close") return onClose();
    if ("Focus" in command) {
      dialog.current?.querySelector<HTMLElement>(`[data-folder="${command.Focus}"]`)?.focus();
      return;
    }
    if (pending.current) return;
    const { folder, action } = command.Act;
    pending.current = true;
    setBusy(true);
    setError("");
    setCompleted(undefined);
    try {
      await editorFolderAction(folder, action);
      setCompleted(action);
    } catch (reason) { setError(String(reason)); }
    finally { pending.current = false; setBusy(false); }
  }

  return <dialog ref={dialog} className="workbench-dialog environment-dialog" aria-labelledby={title} aria-modal="true"
    onCancel={event => { event.preventDefault(); onClose(); }}
    onKeyDown={event => {
      event.stopPropagation();
      trapFocus(event, event.currentTarget);
    }}>
    <Rsx view="EnvironmentDialog" send={send} snapshot={{ title, paths, error, busy, completed }}
      slots={{ copy: <Icon name="copy" />, open: <Icon name="open" /> }} />
  </dialog>;
}
