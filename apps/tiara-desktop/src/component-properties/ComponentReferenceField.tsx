import { useState } from "react";

export function ComponentReferenceField({ label, disabled, onRename }: {
  label: string;
  disabled: boolean;
  onRename: (label: string) => void;
})
{
  const [name, setName] = useState(label);
  return <form className="component-reference" onKeyDown={(event) => event.stopPropagation()} onSubmit={(event) =>
  {
    event.preventDefault();
    if (!disabled && name !== label) { onRename(name); }
  }}>
    <label>Reference<input value={name} onChange={(event) => setName(event.target.value)} maxLength={256} disabled={disabled} /></label>
    <button type="submit" disabled={disabled || name === label}>Rename</button>
  </form>;
}
