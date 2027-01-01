import { useLayoutEffect, useState, type ReactNode } from "react";
import { Rsx } from "./instruments/Rsx";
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
  const [element, attach] = useState<SVGGElement | null>(null);
  const [bounds, setBounds] = useState<{ x: number; y: number; width: number; height: number; anchor: number[]; screen: number[]; zoom: number }>();
  useLayoutEffect(() =>
  {
    if (!element) return;
    const measure = () =>
    {
      if (element.querySelector('[data-equation-text][visibility="hidden"]')) { return; }
      const box = element.getBBox();
      const start = anchor.getBoundingClientRect();
      setBounds({ x: box.x, y: box.y, width: box.width, height: box.height,
        anchor: [start.left, start.top], screen: [window.innerWidth, window.innerHeight], zoom: anchor.getScreenCTM()?.a ?? 1 });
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
  }, [element, anchor, dismiss]);

  return createPortal(<Rsx view="AnnotationPopup" snapshot={{ id, bounds }} slots={{
    content: <g ref={attach} className="sheet-annotation">{children}</g>,
  }} />, document.body);
}
