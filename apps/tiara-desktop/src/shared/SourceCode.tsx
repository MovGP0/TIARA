import { useImperativeHandle, useLayoutEffect, useMemo, useRef, type ComponentProps } from "react";
import { tokens, type Language } from "./syntax";
import "./source-code.css";

type CodeProps = Omit<ComponentProps<"pre">, "children"> & { language: Language; children: string };

export function SourceCode({ language, children, ...props }: CodeProps)
{
  const content = useMemo(() => Array.from(tokens(language, children), ({ value, kind }, i) =>
    kind ? <span key={i} data-token={kind}>{value}</span> : value), [language, children]);
  return <pre {...props} data-language={language} onCopy={event => {
    // Chromium's rendered selection omits the last newline in a pre.
    const selection = window.getSelection();
    if (!selection || selection.rangeCount !== 1 || selection.isCollapsed) return;
    const range = selection.getRangeAt(0);
    if (!event.currentTarget.contains(range.commonAncestorContainer)) return;
    event.clipboardData.setData("text/plain", range.toString());
    event.preventDefault();
  }}>{content}</pre>;
}

type EditorProps = ComponentProps<"textarea"> & { language?: Language; value: string };

// The native textarea owns the value, selection, IME, clipboard and undo stack.
// Only its ink is replaced. Keep it mounted even when the property name changes.
export function SourceEditor({ language, value, ref, onScroll, ...props }: EditorProps)
{
  const input = useRef<HTMLTextAreaElement>(null);
  const layer = useRef<HTMLPreElement>(null);
  useImperativeHandle(ref, () => input.current!, []);
  function align() {
    const field = input.current, pre = layer.current;
    if (!field || !pre) return;
    pre.scrollTop = field.scrollTop;
    pre.scrollLeft = field.scrollLeft;
  }
  useLayoutEffect(() => {
    const field = input.current, pre = layer.current;
    if (!field || !pre) return;
    function resize() {
      if (!field || !pre) return;
      pre.style.width = field.clientWidth + "px";
      pre.style.height = field.clientHeight + "px";
      align();
    }
    const observer = new ResizeObserver(resize);
    observer.observe(field);
    resize();
    return () => observer.disconnect();
  }, [language]);
  useLayoutEffect(align, [language, value]);

  return <span className="source-editor" data-language={language}>
    <textarea {...props} ref={input} value={value} onScroll={event => { align(); onScroll?.(event); }}
      {...(language && { wrap: "off", spellCheck: false, autoCorrect: "off", autoCapitalize: "off" })} />
    {language && <SourceCode ref={layer} aria-hidden="true" language={language}>{value}</SourceCode>}
  </span>;
}
