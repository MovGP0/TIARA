import { useId, useLayoutEffect, useState } from "react";
import { editorFont } from "../python-shell/EditorSettings";
import { tokens, type FabricationLanguage } from "../shared/syntax";
import "../shared/source-code.css";
import "./source-text.css";

type WindowKey = { generation: number; first: number; end: number };
export type InkQuery = { key: WindowKey; text: string };
type Highlight = { key: WindowKey; spans?: { value: string; kind?: string }[] };

// Browser selection offsets count UTF-16 code units. The Rust line index uses the same units.
export function useSourceText(language: FabricationLanguage, active: boolean)
{
  const fieldId = useId();
  const [font] = useState(editorFont);
  const [mounted, setMounted] = useState(false);
  const [ink, setInk] = useState<Highlight>();
  const [viewport, setViewport] = useState({ top: 0, left: 0, width: 0, height: 0, caret: 0 });

  useLayoutEffect(() =>
  {
    const field = document.getElementById(fieldId);
    if (!mounted || !(field instanceof HTMLTextAreaElement)) { return; }
    function align()
    {
      if (!(field instanceof HTMLTextAreaElement)) { return; }
      const top = field.scrollTop, left = field.scrollLeft, width = field.clientWidth, height = field.clientHeight;
      const caret = field.selectionDirection === "backward" ? field.selectionStart : field.selectionEnd;
      setViewport(last => last.top === top && last.left === left && last.width === width && last.height === height
        && last.caret === caret ? last : { top, left, width, height, caret });
    }
    const observer = new ResizeObserver(align);
    observer.observe(field);
    const events = ["scroll", "selectionchange", "select"];
    for (const event of events) { field.addEventListener(event, align); }
    align();
    return () =>
    {
      observer.disconnect();
      for (const event of events) { field.removeEventListener(event, align); }
    };
  }, [fieldId, mounted]);
  useLayoutEffect(() =>
  {
    if (mounted && active && !document.querySelector("dialog[open]")) { document.getElementById(fieldId)?.focus(); }
  }, [fieldId, mounted, active]);

  function highlight({ key, text }: InkQuery)
  {
    const spans = [];
    for (const token of tokens(language, text))
    {
      if (spans.length === 4096) { setInk({ key }); return; }
      spans.push(token);
    }
    setInk({ key, spans });
  }

  return { mounted, mount: () => setMounted(true), highlight, snapshot: { fieldId, font, viewport, ink } };
}
