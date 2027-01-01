import { useId, useLayoutEffect, useRef, useState } from "react";
import type { PointerEvent } from "react";
import type { NetlistEditorController } from "./controller";
import { closeShortcut, findShortcut, helpShortcut, replaceShortcut, searchAgainShortcut } from "./selection";

import { Rsx } from "../instruments/Rsx";
import type { NetlistFindOptions, NetlistReplaceOptions } from "./types";

type SearchCommand =
  | { type: "MountCommand" | "CloseCommand" | "FindCommand" }
  | { type: "ReplaceCommand"; mode: "one" | "all" }
  | { type: "EditCommand"; patch: Partial<NetlistFindOptions & NetlistReplaceOptions> };

/** Modeless search controls leave the source and its caret available. */
export function NetlistFindWindow({ controller, focusRequest, onOpen }: { controller: NetlistEditorController; focusRequest: number; onOpen: (mode: "find" | "replace") => void })
{
  const state = controller.getSnapshot();
  const [mounted, setMounted] = useState(false);
  const ref = useRef<HTMLElement>(null);
  const drag = useRef<{ id: number; x: number; y: number } | null>(null);
  const [position, setPosition] = useState({ x: 24, y: 70 });
  const id = useId();
  const blocked = !controller.canSelectAll;
  const focusedRequest = useRef<number | null>(null);
  useLayoutEffect(() =>
  {
    const pane = ref.current;
    const parent = pane?.offsetParent;
    if (!pane || !parent) { return; }
    // The modeless search window shares the editor's coordinate system.
    // Refit after docking, splitter changes and native window resizes.
    const fit = () => setPosition(previous =>
    {
      const x = Math.max(0, Math.min(previous.x, parent.clientWidth - pane.offsetWidth));
      const y = Math.max(0, Math.min(previous.y, parent.clientHeight - pane.offsetHeight));
      return x === previous.x && y === previous.y ? previous : { x, y };
    });
    fit();
    const observer = new ResizeObserver(fit);
    observer.observe(parent);
    observer.observe(pane);
    return () => observer.disconnect();
  }, []);
  const replacing = state.info.search.replaceOpen;
  const title = replacing ? "Replace" : "Find";
  const options = replacing ? state.replaceDraft : state.searchDraft;
  const close = () => controller.command({ type: "closeFind" });
  useLayoutEffect(() =>
  {
    if (mounted && !blocked && focusedRequest.current !== focusRequest)
    {
      const query = document.getElementById(id + "-query");
      if (!(query instanceof HTMLInputElement)) return;
      const focus = () => {
        if (query.matches(":disabled")) return;
        query.focus();
        query.select();
        focusedRequest.current = focusRequest;
      };
      if (!query.matches(":disabled")) { focus(); return; }
      // The RSX fieldset can still be applying the unblock notification.
      const observer = new MutationObserver(focus);
      observer.observe(query.closest("fieldset")!, { attributes: true, attributeFilter: ["disabled"] });
      return () => observer.disconnect();
    }
  }, [focusRequest, blocked, mounted, id]);
  function send(command: SearchCommand) {
    switch (command.type) {
      case "MountCommand": return setMounted(true);
      case "CloseCommand": return close();
      case "FindCommand": return controller.find();
      case "ReplaceCommand": return controller.replace(command.mode);
      case "EditCommand": return replacing
        ? controller.changeReplaceOptions(command.patch)
        : controller.changeFindOptions(command.patch);
    }
  }
  function move(event: PointerEvent<HTMLElement>)
  {
    const current = drag.current;
    if (!current || current.id !== event.pointerId) { return; }
    const parent = ref.current?.offsetParent as HTMLElement | null;
    setPosition({ x: Math.max(0, Math.min((parent?.clientWidth ?? 760) - (ref.current?.offsetWidth ?? 320), event.clientX - current.x)),
      y: Math.max(0, Math.min((parent?.clientHeight ?? 480) - (ref.current?.offsetHeight ?? 220), event.clientY - current.y)) });
  }
  return <section ref={ref} className="netlist-find-window island" role="dialog" aria-labelledby={`${id}-title`} aria-modal={false}
    aria-busy={state.busy} style={{ left: position.x, top: position.y }} onKeyDown={(event) =>
    {
      event.stopPropagation();
      if (closeShortcut(event.nativeEvent)) { event.preventDefault(); controller.close(); }
      if (helpShortcut(event.nativeEvent)) { event.preventDefault(); if (!event.repeat) { controller.help(); } }
      if (event.key === "Escape") { event.preventDefault(); if (!blocked) { close(); } }
      if (findShortcut(event.nativeEvent)) { event.preventDefault(); onOpen("find"); }
      if (replaceShortcut(event.nativeEvent)) { event.preventDefault(); onOpen("replace"); }
      if (searchAgainShortcut(event.nativeEvent)) { event.preventDefault(); controller.searchAgain(); }
    }}>
    <header className="netlist-editor-heading" onPointerDown={(event) =>
    {
      if (event.button !== 0 || !event.isPrimary || (event.target as Element).closest("button")) { return; }
      event.preventDefault();
      drag.current = { id: event.pointerId, x: event.clientX - position.x, y: event.clientY - position.y };
      event.currentTarget.setPointerCapture(event.pointerId);
    }} onPointerMove={move} onPointerUp={() => { drag.current = null; }} onLostPointerCapture={() => { drag.current = null; }}>
      <h2 id={`${id}-title`}>{title}</h2><button type="button" aria-label={`Close ${title}`} disabled={blocked} onClick={close}>×</button>
    </header>
    <Rsx view="NetlistFindWindow" send={send} snapshot={{
      id, blocked, replacing, options, canReplace: controller.canReplace, error: state.error,
      outcome: state.info.search.outcome, query: state.info.search.options.query,
      replacementCount: state.info.search.replacementCount,
    }} />
  </section>;
}
