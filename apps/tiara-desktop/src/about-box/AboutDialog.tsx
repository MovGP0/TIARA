import { useEffect, useId, useState } from "react";
import { Rsx } from "../instruments/Rsx";
import * as bridge from "../bridge";
import { trapFocus, useModal } from "../shared/modal";
import type { ApplicationInfo } from "./types";
import databaseLicense from "./SurrealDB-LICENSE.txt?raw";
import "./about-box.css";

function buildDate(timestamp: string | null): string
{
  if (timestamp == null) { return "Not recorded"; }
  const date = new Date(Number(timestamp) * 1000);
  return Number.isFinite(date.getTime()) ? date.toLocaleString() : `${timestamp} seconds since Unix epoch`;
}

export function AboutDialog({ onClose }: { onClose: () => void })
{
  const ref = useModal("[data-about-ok]");
  const title = useId();
  const [info, setInfo] = useState<ApplicationInfo | null>(null);
  const [error, setError] = useState("");
  const [openingLink, setOpeningLink] = useState(false);
  useEffect(() =>
  {
    let current = true;
    void bridge.readApplicationInfo().then((value) => { if (current) { setInfo(value); } })
      .catch((reason) => { if (current) { setError(String(reason)); } });
    return () => { current = false; };
  }, []);
  return <dialog ref={ref} className="workbench-dialog about-dialog" aria-labelledby={title} aria-modal="true" tabIndex={-1}
    onCancel={(event) => { event.preventDefault(); event.stopPropagation(); onClose(); }} onKeyDown={(event) =>
    {
      event.stopPropagation(); trapFocus(event, ref.current!);
      if (event.key === "F5" || ((event.ctrlKey || event.metaKey) && ["n", "o", "s"].includes(event.key.toLowerCase()))) { event.preventDefault(); }
    }}>
    <form onSubmit={(event) => { event.preventDefault(); onClose(); }}>
      <Rsx<"close" | "repository"> view="AboutInformation"
        snapshot={{ title, info, date: info && buildDate(info.buildTimestamp), databaseLicense, error, openingLink }}
        send={command => {
          if (command === "close") { onClose(); return; }
          setOpeningLink(true); setError("");
          void bridge.openSourceRepository().catch(reason => setError(String(reason))).finally(() => setOpeningLink(false));
        }} />
    </form>
  </dialog>;
}
