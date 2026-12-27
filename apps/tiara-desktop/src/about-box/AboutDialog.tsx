import { useEffect, useId, useState } from "react";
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
      <header><h2 id={title}>About TIARA</h2><button type="button" aria-label="Close About TIARA" onClick={onClose}>×</button></header>
      <section className="about-information" aria-label="Application information">
        {info ? <>
          <h3>{info.name}</h3><p>Electronic circuit workbench</p>
          <dl><dt>Version</dt><dd>{info.version}</dd><dt>Build date</dt><dd>{buildDate(info.buildTimestamp)}</dd>
            <dt>Platform</dt><dd>{info.operatingSystem} · {info.architecture}</dd><dt>License</dt><dd>{info.license}</dd></dl>
          {info.copyright && <p>{info.copyright}</p>}
          <p className="about-repository">{info.repository}</p>
          <button type="button" disabled={openingLink} title={info.repository} onClick={() =>
          {
            setOpeningLink(true); setError("");
            void bridge.openSourceRepository().catch((reason) => setError(String(reason))).finally(() => setOpeningLink(false));
          }}>Open source repository</button>
          <details><summary tabIndex={0}>License text</summary><pre>{info.licenseText}</pre></details>
          <details><summary tabIndex={0}>SurrealDB license</summary><pre>{databaseLicense}</pre></details>
        </> : !error && <p role="status">Loading application information…</p>}
        {error && <p className="dialog-error" role="alert">{error}</p>}
      </section>
      <footer><span className="toolbar-spacer" /><button data-about-ok type="submit" className="primary">OK</button></footer>
    </form>
  </dialog>;
}
