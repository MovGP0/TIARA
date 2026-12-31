import type { XmlTranslation } from "../bridge";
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
    <p className="translation-summary">{changes.length === 1 ? "One note matches" : `${changes.length} notes match`} by ID
      in <strong>{target}</strong>.</p>
    <p className="translation-source">Translation file <bdi>{filename}</bdi></p>
    <ol aria-label="Note changes" tabIndex={0}>
      {changes.map(({ id, before, after }) => <li key={id}>
        <code>{id}</code>
        <div>
          <h3>Current text</h3>
          <p dir="auto">{before || <em>Empty</em>}</p>
        </div>
        <div>
          <h3>Translation</h3>
          <p dir="auto">{after || <em>Empty</em>}</p>
        </div>
      </li>)}
    </ol>
    <p>You can undo all changes in one step.</p>
  </Dialog>;
}
