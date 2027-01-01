import { useLayoutEffect, useRef, useState } from "react";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import type { Layout } from "./types";
import "./board-print.css";

type Bounds = Pick<DOMRect, "x" | "y" | "width" | "height">;

export function BoardPrint({ layout, name, onClose }: { layout: Layout; name: string; onClose: () => void })
{
  const root = useRef<HTMLDivElement>(null);
  const [bounds, setBounds] = useState<Bounds>();
  const [invalid, setInvalid] = useState<string>();
  const [failure, setFailure] = useState("");

  useLayoutEffect(() =>
  {
    const host = root.current!;
    function measure()
    {
      const artwork = host.querySelector<SVGGElement>("[data-artwork]");
      if (!artwork) { return; }
      const { x, y, width, height } = artwork.getBBox();
      setBounds(old => old && old.x === x && old.y === y && old.width === width && old.height === height
        ? old : { x, y, width, height });
    }
    const observer = new MutationObserver(measure);
    observer.observe(host, { subtree: true, childList: true, attributes: true, characterData: true });
    measure();
    return () => observer.disconnect();
  }, []);

  function print()
  {
    if (invalid !== "") { return; }
    try { setFailure(""); window.print(); }
    catch (why) { setFailure("Cannot open the print dialog. " + String(why)); }
  }
  return <Dialog title="Print PCB" className="pcb-print" busy={false} showHelp={false} helpAvailable={false}
    error={invalid || failure} onCancel={onClose} onSubmit={print} initialFocus="select" submitDisabled={invalid !== ""}
    cancelLabel="Close" submitLabel="Print…" onKeyDown={event =>
    {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "p")
      {
        event.preventDefault();
        if (!event.repeat) { print(); }
      }
      if (event.key === "Enter" && event.target instanceof HTMLInputElement) { event.preventDefault(); }
    }}>
    <div ref={root} style={{ display: "contents" }} onChange={() => setFailure("")}>
      <Rsx<string> view="BoardPrint" snapshot={{ layout, name, bounds }} send={setInvalid} />
    </div>
  </Dialog>;
}
