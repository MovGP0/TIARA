import { Rsx } from "../instruments/Rsx";

type RenameCommand = { label: string };

export function ComponentReferenceField({ label, disabled, onRename }: {
  label: string;
  disabled: boolean;
  onRename: (label: string) => void;
}) {
  return <Rsx view="ComponentReferenceField" key={label} snapshot={{ label, disabled }}
    send={(command: RenameCommand) => onRename(command.label)} />;
}
