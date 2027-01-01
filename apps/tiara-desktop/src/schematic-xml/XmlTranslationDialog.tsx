import type { XmlTranslation } from "../bridge";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import "./translation.css";

interface Props
{
  preview: XmlTranslation;
  target: string;
  busy: boolean;
  onFinish: (apply: boolean) => void;
}

export function XmlTranslationDialog({ preview, target, busy, onFinish }: Props)
{
  const { filename, changes } = preview;
  return <Dialog title="Review XML translation" className="xml-translation"
    busy={busy} error="" showHelp={false} helpAvailable={false} initialFocus="ol"
    submitLabel="Apply translation" submitDisabled={!changes.length}
    onSubmit={() => onFinish(true)} onCancel={() => onFinish(false)}>
    <Rsx view="XmlTranslationReview" snapshot={{ filename, changes, target }} />
  </Dialog>;
}
