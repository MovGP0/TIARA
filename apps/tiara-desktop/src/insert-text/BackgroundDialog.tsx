import { useState } from "react";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";

interface Props { initial: number; onAccept: (value: number) => void; onCancel: () => void }

export function BackgroundDialog({ initial, onAccept, onCancel }: Props)
{
  const [color, setColor] = useState<number | null>(null);
  const [ready, setReady] = useState(false);
  return <Dialog title="Background color" busy={false} error={ready && color === null ? "Enter a color such as #DBEAFE." : ""}
    initialFocus="input[type=text]" showHelp={false} helpAvailable={false} className="text-background-dialog"
    onSubmit={() => { if (color !== null) { onAccept(color); } }} submitDisabled={color === null} onCancel={onCancel}>
    <Rsx<{ ColorEvent: number | null }> view="BackgroundDialog" snapshot={initial}
      send={({ ColorEvent }) => { setReady(true); setColor(ColorEvent); }} />
  </Dialog>;
}
