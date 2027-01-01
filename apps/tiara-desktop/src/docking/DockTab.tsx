import type { ComponentProps } from "react";

type Props = Omit<ComponentProps<"button">, "role" | "onContextMenu"> & {
  kind: "document" | "tool";
  menu?: (x: number, y: number) => void;
};

/** Document groups and edge groups share tab navigation and menu gestures. */
export function DockTab({ kind, menu, onKeyDown, ...props }: Props) {
  return <button type="button" role="tab" data-tab-kind={kind} {...props}
    onContextMenu={event => {
      if (menu) { event.preventDefault(); menu(event.clientX, event.clientY); }
    }}
    onKeyDown={event => {
      onKeyDown?.(event);
      if (event.defaultPrevented) { return; }
      if (menu && (event.key === "ContextMenu" || (event.shiftKey && event.key === "F10"))) {
        const rect = event.currentTarget.getBoundingClientRect();
        event.preventDefault(); event.stopPropagation(); menu(rect.left, rect.bottom);
        return;
      }
      const list = event.currentTarget.closest('[role="tablist"]');
      if (!list) { return; }
      const tabs = Array.from(list.querySelectorAll<HTMLButtonElement>('[role="tab"]:enabled'));
      const index = tabs.indexOf(event.currentTarget);
      const next = ({ Home: 0, End: tabs.length - 1, ArrowLeft: index - 1, ArrowRight: index + 1 } as Record<string, number>)[event.key];
      if (next === undefined || !tabs.length) { return; }
      event.preventDefault(); event.stopPropagation();
      const target = tabs[(next + tabs.length) % tabs.length];
      target.focus();
      if (kind === "tool") {
        target.click();
        requestAnimationFrame(() => (document.getElementById(target.id) ?? target).focus());
      }
    }} />;
}
