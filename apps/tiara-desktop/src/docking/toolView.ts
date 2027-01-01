// The host owns React state, acquisition and hardware. Project only the tool
// subtree. Stable node identities let the receiving view retain focus and scroll.
type ElementView = {
  key: number; tag: string; svg: boolean; attrs: Record<string, string>; children: NodeView[];
  value?: string; checked?: boolean; pixels?: string;
};
type NodeView = string | ElementView;
export type InstrumentView = { title: string; nodes: NodeView[]; paused: boolean };
export type InstrumentControl = {
  key: number; action: "click" | "input" | "change" | "focusout" | "pointerdown" | "keydown";
  value?: string; code?: string;
};

function field(node: Element)
{
  return node instanceof HTMLInputElement || node instanceof HTMLTextAreaElement || node instanceof HTMLSelectElement;
}

export function project(root: HTMLElement)
{
  let next = 0;
  const keys = new WeakMap<Element, number>();
  const targets = new Map<number, Element>();
  function read(node: Node): NodeView
  {
    if (!(node instanceof Element)) { return node.nodeType === Node.TEXT_NODE ? node.textContent ?? "" : ""; }
    const key = keys.get(node) ?? ++next;
    keys.set(node, key);
    targets.set(key, node);
    return {
      key, tag: node.localName, svg: node instanceof SVGElement,
      attrs: Object.fromEntries(Array.from(node.attributes, a => [a.name, a.value])),
      children: Array.from(node.childNodes, read),
      value: field(node) ? node.value : undefined,
      checked: node instanceof HTMLInputElement ? node.checked : undefined,
      pixels: node instanceof HTMLCanvasElement ? node.toDataURL() : undefined,
    };
  }
  return {
    snapshot(): InstrumentView {
      targets.clear();
      return { title: root.querySelector(".vi-panel")?.getAttribute("aria-label") ?? root.parentElement?.querySelector("[role=tab][aria-selected=true]")?.getAttribute("aria-label") ?? "Tool",
        nodes: Array.from(root.childNodes, read), paused: false };
    },
    control({ key, action, value, code }: InstrumentControl) {
      const target = targets.get(key);
      if (!target || !root.contains(target) || target.matches(":disabled")) { return; }
      if (action === "click" && target instanceof HTMLElement) {
        target.dispatchEvent(new MouseEvent("click", { bubbles: true, detail: 1 }));
      } else if (action === "pointerdown") {
        target.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, isPrimary: true }));
      } else if (field(target)) {
        if (action === "keydown") {
          target.dispatchEvent(new KeyboardEvent("keydown", { key: code, bubbles: true }));
        } else if (action === "focusout") {
          target.dispatchEvent(new FocusEvent("focusout", { bubbles: true }));
        } else if ((action === "input" || action === "change") && typeof value === "string") {
          // React tracks controlled fields with an instance setter.
          Object.getOwnPropertyDescriptor(Object.getPrototypeOf(target), "value")?.set?.call(target, value);
          target.dispatchEvent(new Event(action, { bubbles: true }));
        }
      }
    },
  };
}

export function display(root: HTMLElement, send: (control: InstrumentControl) => void)
{
  const elements = new Map<number, Element>();
  const keys = new WeakMap<Element, number>();
  const events = new AbortController();
  for (const action of ["click", "pointerdown", "input", "change", "focusout", "keydown"] as const) {
    root.addEventListener(action, event => {
      if (!(event.target instanceof Element)) { return; }
      const target = event.target.closest("button,input,textarea,select,summary,[role=button]") ?? event.target;
      const key = keys.get(target);
      if (!key) { return; }
      const toggle = target.matches("input[type=checkbox],input[type=radio]");
      if (action === "click" && field(target) && !toggle) { return; }
      if ((action === "change" || action === "input") && (toggle || !field(target))) { return; }
      if (action === "keydown" && event instanceof KeyboardEvent && event.key === "Enter" && field(target)) {
        target.blur();
      }
      send({ key, action, value: field(target) ? target.value : undefined,
        code: event instanceof KeyboardEvent ? event.key : undefined });
    }, { signal: events.signal });
  }
  function reconcile(parent: Element, nodes: NodeView[], live: Set<number>)
  {
    nodes.forEach((node, i) => {
      const old = parent.childNodes[i];
      if (typeof node === "string") {
        if (old instanceof Text) { if (old.data !== node) { old.data = node; } }
        else { parent.insertBefore(document.createTextNode(node), old ?? null); }
        return;
      }
      live.add(node.key);
      const el = elements.get(node.key) ?? (node.svg
        ? document.createElementNS("http://www.w3.org/2000/svg", node.tag) : document.createElement(node.tag));
      keys.set(el, node.key);
      elements.set(node.key, el);
      if (old !== el) { parent.insertBefore(el, old ?? null); }
      for (const attr of Array.from(el.attributes)) {
        if (!Object.hasOwn(node.attrs, attr.name)) { el.removeAttribute(attr.name); }
      }
      for (const [name, value] of Object.entries(node.attrs)) {
        if (el.getAttribute(name) !== value) { el.setAttribute(name, value); }
      }
      reconcile(el, node.children, live);
      if (field(el) && node.value !== undefined && el !== document.activeElement && el.value !== node.value) {
        el.value = node.value;
      }
      if (el instanceof HTMLInputElement && node.checked !== undefined) { el.checked = node.checked; }
      if (node.pixels && el instanceof HTMLCanvasElement) {
        const image = new Image();
        image.onload = () => el.getContext("2d")?.drawImage(image, 0, 0);
        image.src = node.pixels;
      }
    });
    while (parent.childNodes.length > nodes.length) { parent.lastChild?.remove(); }
  }
  return {
    update(view: InstrumentView) {
      const live = new Set<number>();
      reconcile(root, view.nodes, live);
      for (const key of elements.keys()) { if (!live.has(key)) { elements.delete(key); } }
    },
    stop: () => events.abort(),
  };
}
