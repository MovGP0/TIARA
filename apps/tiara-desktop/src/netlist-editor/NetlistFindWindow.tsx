import { useId, useLayoutEffect, useRef, useState } from "react";
import type { PointerEvent } from "react";
import type { NetlistEditorController } from "./controller";
import { closeShortcut, findShortcut, helpShortcut, replaceShortcut, searchAgainShortcut } from "./selection";

/** Modeless search controls leave the source and its caret available. */
export function NetlistFindWindow({ controller, focusRequest, onOpen }: { controller: NetlistEditorController; focusRequest: number; onOpen: (mode: "find" | "replace") => void })
{
  const state = controller.getSnapshot();
  const query = useRef<HTMLInputElement>(null);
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
    if (!blocked && focusedRequest.current !== focusRequest)
    {
      query.current?.focus(); query.current?.select(); focusedRequest.current = focusRequest;
    }
  }, [focusRequest, blocked]);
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
    <form onSubmit={(event) => { event.preventDefault(); if (!blocked && options.query.length > 0) { controller.find(); } }}>
      <fieldset disabled={blocked}>
        <label htmlFor={`${id}-query`}>Find what</label>
        <input ref={query} id={`${id}-query`} value={options.query} onChange={(event) => replacing
          ? controller.changeReplaceOptions({ query: event.currentTarget.value }) : controller.changeFindOptions({ query: event.currentTarget.value })} />
        {replacing && <><label htmlFor={`${id}-replacement`}>Replace with</label>
          <input id={`${id}-replacement`} value={state.replaceDraft.replacement} onChange={(event) => controller.changeReplaceOptions({ replacement: event.currentTarget.value })} /></>}
        <label><input type="checkbox" checked={options.caseSensitive} onChange={(event) => replacing
          ? controller.changeReplaceOptions({ caseSensitive: event.currentTarget.checked }) : controller.changeFindOptions({ caseSensitive: event.currentTarget.checked })} />Match case</label>
        <label><input type="checkbox" checked={options.wholeWord} onChange={(event) => replacing
          ? controller.changeReplaceOptions({ wholeWord: event.currentTarget.checked }) : controller.changeFindOptions({ wholeWord: event.currentTarget.checked })} />Whole words only</label>
        {!replacing && <fieldset className="netlist-find-direction"><legend>Direction</legend>
          <label><input type="radio" name={`${id}-direction`} checked={state.searchDraft.direction === "backward"} onChange={() => controller.changeFindOptions({ direction: "backward" })} />Up</label>
          <label><input type="radio" name={`${id}-direction`} checked={state.searchDraft.direction === "forward"} onChange={() => controller.changeFindOptions({ direction: "forward" })} />Down</label>
        </fieldset>}
      </fieldset>
      <p role="status">{state.info.search.outcome === "notFound" ? `Not found: ${state.info.search.options.query}`
        : state.info.search.outcome === "replaced" ? `Replaced ${state.info.search.replacementCount} match(es).`
        : state.info.search.outcome === "found" ? "Match selected in the netlist source." : "Search from the source caret or selection."}</p>
      {state.error && <p className="dialog-error" role="alert">{state.error}</p>}
      <footer><button type="button" disabled={blocked} onClick={close}>Cancel</button>
        {replacing && <><button type="button" disabled={!controller.canReplace || options.query.length === 0} onClick={() => controller.replace("one")}>Replace</button>
          <button type="button" disabled={!controller.canReplace || options.query.length === 0} onClick={() => controller.replace("all")}>Replace All</button></>}
        <button type="submit" className="primary" disabled={blocked || options.query.length === 0}>Find Next</button></footer>
    </form>
  </section>;
}
