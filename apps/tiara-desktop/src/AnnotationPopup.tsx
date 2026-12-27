import { useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";

interface PopupProps
{
  id: string;
  anchor: SVGGElement;
  children: ReactNode;
  dismiss: () => void;
}

/** Render the expanded note outside the measured sheet and its printable SVG. */
export function AnnotationPopup({ id, anchor, children, dismiss }: PopupProps)
{
  const content = useRef<SVGGElement>(null);
  const [layout, setLayout] = useState<{ left: number; top: number; width: number; height: number; viewBox: string }>();
  useLayoutEffect(() =>
  {
    const element = content.current!;
    const measure = () =>
    {
      if (element.querySelector('[data-equation-text][visibility="hidden"]')) { return; }
      const box = element.getBBox();
      const start = anchor.getBoundingClientRect();
      const zoom = Math.abs(anchor.getScreenCTM()?.a ?? 1);
      const width = Math.max(1, box.width);
      const height = Math.max(1, box.height);
      const scale = Math.min(zoom, Math.max(1, window.innerWidth - 32) / width, Math.max(1, window.innerHeight - 32) / height);
      const left = Math.max(6, Math.min(start.left + 16, window.innerWidth - width * scale - 24));
      const top = Math.max(6, Math.min(start.top, window.innerHeight - height * scale - 24));
      setLayout({ left, top, width: width * scale, height: height * scale, viewBox: `${box.x} ${box.y} ${width} ${height}` });
    };
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    measure();
    const onKey = (event: KeyboardEvent) =>
    {
      if (event.key === "Escape")
      {
        event.stopPropagation();
        dismiss();
      }
    };
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("resize", dismiss);
    window.addEventListener("wheel", dismiss, true);
    return () =>
    {
      observer.disconnect();
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("resize", dismiss);
      window.removeEventListener("wheel", dismiss, true);
    };
  }, [anchor, dismiss]);

  return createPortal(<div role="tooltip" id={id} className="annotation-popup"
    style={{ left: layout?.left, top: layout?.top, visibility: layout ? "visible" : "hidden" }}>
    <svg viewBox={layout?.viewBox} width={layout?.width} height={layout?.height}>
      <g ref={content} className="sheet-annotation">{children}</g>
    </svg>
  </div>, document.body);
}
