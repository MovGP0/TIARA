import { useLayoutEffect, useMemo, useRef, useState } from "react";
import example from "../../examples/image-import/Divider.png?url";
import { Dialog } from "../shared/Dialog";
import { Rsx } from "../instruments/Rsx";
import { scan } from "./scan";
import { Overlay } from "./Overlay";
import { inspect, type Row } from "./review";
import type { Candidate, Point, Scan } from "./types";
import "./image-import.css";

interface Props { onClose: () => void; onImport: (name: string, circuit: Candidate) => Promise<void> }
interface Preview {
  circuit: Candidate; selected: Row; visible: boolean; zoom: number;
  name: string; confirmed: boolean; revision: number;
}
type ImageCommand = "Choose" | "Example" | "Load" | "Focus" | "ClearError" | { Preview: Preview };
type ImageEvent = "File" | "Failed" | { Loaded: { name: string; circuit: Candidate } }
  | { Select: Row } | { Move: { pin: number; point: Point } };

// The desktop CSP permits bundled images via img-src, but restricts fetch to IPC.
async function divider(): Promise<Blob>
{
  const image = new Image();
  image.src = example;
  await image.decode();
  const canvas = document.createElement("canvas");
  canvas.width = image.naturalWidth;
  canvas.height = image.naturalHeight;
  const context = canvas.getContext("2d");
  if (!context) throw new Error("Cannot read the divider example.");
  context.drawImage(image, 0, 0);
  return new Promise((resolve, reject) => canvas.toBlob(blob => {
    if (blob) resolve(blob);
    else reject(new Error("Cannot read the divider example."));
  }));
}

export function ImageImportDialog({ onClose, onImport }: Props)
{
  const file = useRef<HTMLInputElement>(null);
  const pending = useRef<File | "example">("example");
  const [image, setImage] = useState<Scan>();
  const [preview, setPreview] = useState<Preview>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [event, setEvent] = useState<{ id: number; action?: ImageEvent }>({ id: 0 });
  function dispatch(action: ImageEvent) { setEvent(old => ({ id: old.id + 1, action })); }

  const check = useMemo(() => {
    if (!image || !preview) return;
    const { issues, problem, open, junctions } = inspect(image, preview.circuit);
    return { issues, problem, open, junctions: Object.fromEntries(junctions), revision: preview.revision };
  }, [image, preview]);

  useLayoutEffect(() => {
    const dialog = file.current?.closest("dialog");
    dialog?.querySelector<HTMLElement>(".image-rows [aria-pressed=true]")?.scrollIntoView({ block: "nearest" });
  }, [image, preview?.selected.section, preview?.selected.index]);

  async function run(operation: () => Promise<void>) {
    if (busy) return;
    setBusy(true);
    setError("");
    try { await operation(); }
    catch (reason) { setError(String(reason)); dispatch("Failed"); }
    finally { setBusy(false); }
  }
  function send(command: ImageCommand) {
    switch (command) {
      case "Focus": {
        const dialog = file.current?.closest("dialog");
        dialog?.querySelector<HTMLElement>(".image-load")?.focus();
        return;
      }
      case "Choose": return file.current?.click();
      case "ClearError": return setError("");
      case "Example": pending.current = "example"; break;
      case "Load": break;
      default: return setPreview(command.Preview);
    }
    void run(async () => {
      const input = pending.current;
      const result = await scan(input === "example" ? await divider() : input);
      setImage(result);
      dispatch({ Loaded: { name: input === "example" ? "Divider" : input.name.replace(/\.[^.]+$/, ""), circuit: result.circuit } });
    });
  }

  return <Dialog title="Import Schematic Image" className="image-import" busy={busy} error={error}
    initialFocus=".image-load" showHelp={false} helpAvailable={false} onCancel={onClose}
    onSubmit={() => { if (preview?.confirmed) void run(() => onImport(preview.name, preview.circuit)); }}
    submitLabel="Create draft" submitDisabled={!preview?.confirmed}>
    <input hidden ref={file} type="file" aria-label="Schematic image file" accept="image/png,image/jpeg,image/webp"
      onChange={event => {
        const chosen = event.target.files?.[0];
        event.target.value = "";
        if (chosen) { pending.current = chosen; dispatch("File"); }
      }} />
    <Rsx view="ImageImportDialog" send={send} snapshot={{
      ...event, busy, check, image: image && { width: image.width, height: image.height, warnings: image.warnings },
    }} slots={{
      overlay: image && preview && <Overlay image={image} circuit={preview.circuit} selected={preview.selected}
        visible={preview.visible} zoom={preview.zoom} select={row => dispatch({ Select: row })}
        move={(pin, point) => dispatch({ Move: { pin, point } })} />,
    }} />
  </Dialog>;
}
