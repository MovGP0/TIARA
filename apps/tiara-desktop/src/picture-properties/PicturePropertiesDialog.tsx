import { useState } from "react";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import type { PictureProperties, PicturePropertyInfo } from "../types";

interface Props
{
  info: PicturePropertyInfo;
  busy: boolean;
  onHelp: () => Promise<void>;
  onSubmit: (properties: PictureProperties) => Promise<string | null>;
  onCancel: () => void;
}

type PictureCommand = "Clear" | { Invalid: string } | { Submit: PictureProperties };

export function PicturePropertiesDialog({ info, busy, onHelp, onSubmit, onCancel }: Props)
{
  const [sequence, submit] = useState(0);
  const [error, setError] = useState("");
  function send(command: PictureCommand) {
    if (command === "Clear") setError("");
    else if ("Invalid" in command) setError(command.Invalid);
    else void onSubmit(command.Submit).then(why => setError(why ?? ""));
  }
  return <Dialog title="Picture Properties" className="picture-properties-dialog" busy={busy} error={error} helpAvailable={info.helpAvailable}
    onSubmit={() => submit(value => value + 1)} onCancel={onCancel}
    onHelp={() => void onHelp().catch(reason => setError(String(reason)))}>
    <Rsx view="PicturePropertiesDialog" snapshot={{ info, sequence }} send={send} />
  </Dialog>;
}
