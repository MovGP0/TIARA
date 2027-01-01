import { useEffect, useId, useRef, useState } from "react";
import * as bridge from "../bridge";
import { SymbolBody, SymbolPreview } from "../Symbol";
import { paletteViewBox } from "../draftSymbols";
import { Rsx } from "../instruments/Rsx";
import { handleHelpKey, trapFocus, useModal } from "../shared/modal";
import type { FinderChoice, FinderInfo, FinderSelection, MatchPosition } from "./types";
import "./find-component.css";

interface Props
{
  initial: FinderInfo;
  onInsert: (choice: FinderChoice) => void;
  onClose: () => void;
}

type FinderCommand =
  | { type: "input"; query: string; position: MatchPosition | null; version: number }
  | { type: "select"; action: FinderSelection }
  | { type: "key"; key: string }
  | { type: "insert"; id: number | null }
  | { type: "search" | "save" | "help" | "close" | "focus" };

export function FindComponentDialog({ initial, onInsert, onClose }: Props)
{
  const ref = useModal("[data-finder-query]");
  const title = useId();
  const [{ info, version }, setInfo] = useState({ info: initial, version: 0 });
  const revision = useRef(initial.revision);
  const inputVersion = useRef(0);
  const queue = useRef(Promise.resolve());
  const running = useRef(false);
  const [busy, setBusy] = useState(false);
  const [pending, setPending] = useState(0);
  const [error, setError] = useState("");
  const [saved, setSaved] = useState("");
  const { session } = initial;
  const focusList = () => ref.current?.querySelector<HTMLElement>(".finder-results")?.focus();

  useEffect(() =>
  {
    // WASM updates options asynchronously, after the React host commits.
    const host = ref.current!;
    const observer = new MutationObserver(() =>
      host.querySelector('.finder-results [aria-selected="true"]')?.scrollIntoView({ block: "nearest" }));
    observer.observe(host, { subtree: true, childList: true, attributes: true, attributeFilter: ["aria-selected"] });
    return () => observer.disconnect();
  }, [ref]);

  function send(command: FinderCommand)
  {
    if (command.type === "focus") { focusList(); return; }
    if (running.current) { return; }
    if (command.type === "input") { inputVersion.current = command.version; }
    if (command.type === "select") { focusList(); }
    const now = performance.now() | 0;
    const requested = inputVersion.current;
    const update = command.type === "input" || command.type === "select" || command.type === "key";
    if (update) { setPending(count => count + 1); }
    else { running.current = true; setBusy(true); }
    setError(""); setSaved("");

    function apply(next: FinderInfo)
    {
      if (requested !== inputVersion.current) { return; }
      revision.current = next.revision;
      setInfo({ info: next, version: requested });
    }

    // Resolve revisions when the job starts so rapid navigation remains ordered.
    queue.current = queue.current.then(async () =>
    {
      if (requested !== inputVersion.current) { return; }
      switch (command.type)
      {
        case "input": apply(await bridge.changeFinderInput(session, command.query, command.position)); break;
        case "select": apply(await bridge.selectFinder(session, revision.current, command.action)); break;
        case "key": apply(await bridge.finderKey(session, revision.current, command.key, now)); break;
        case "search": apply(await bridge.searchFinder(session)); focusList(); break;
        case "insert":
          if (command.id != null) { apply(await bridge.selectFinder(session, revision.current, { type: "select", id: command.id })); }
          onInsert(await bridge.insertFinder(session, revision.current));
          await bridge.closeFinder(session); onClose(); break;
        case "close": await bridge.closeFinder(session); onClose(); break;
        case "help": await bridge.finderHelp(); break;
        case "save": setSaved(await bridge.exportFinder(session) ?? ""); break;
      }
    }).catch(reason => {
      if (requested === inputVersion.current) { setError(String(reason)); }
    }).finally(() => {
      if (update) { setPending(count => count - 1); }
      else { running.current = false; setBusy(false); }
    });
  }

  const { basicKind, preview, ...results } = info;
  return <dialog ref={ref} className="workbench-dialog finder-dialog" aria-labelledby={title} aria-modal="true" tabIndex={-1}
    onCancel={event => { event.preventDefault(); event.stopPropagation(); send({ type: "close" }); }}
    onKeyDown={event =>
    {
      event.stopPropagation(); trapFocus(event, ref.current!);
      handleHelpKey(event, () => { if (info.helpAvailable) { send({ type: "help" }); } });
      if (event.key === "F5" || ((event.ctrlKey || event.metaKey) && ["n", "o", "s"].includes(event.key.toLowerCase()))) { event.preventDefault(); }
    }}>
    <Rsx view="FindComponentDialog" snapshot={{
      title, info: results, version, busy, pending, error, saved, preview: !!basicKind || !!preview,
    }} send={send} slots={{
      preview: basicKind ? <svg viewBox={paletteViewBox(basicKind)} aria-label={basicKind}><SymbolBody kind={basicKind} /></svg>
        : preview ? <SymbolPreview part={preview.part} symbol={preview.symbol} native={false} /> : null,
    }} />
  </dialog>;
}
