import type { Page } from "@playwright/test";
import { mockTauri } from "./tauri";

// Simulate native delivery only. Each window runs its own React root.
export async function editorWindows(page: Page, setup = (child: Page) => mockTauri(child, () => {
  Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: { metadata: { currentWindow: { label: "dock-editor" } }, invoke: async () => undefined } });
})) {
  const children: Page[] = [];
  const windows = new Map<string, Page>();
  const emit = (target: Page, payload: unknown) => target.evaluate(payload =>
    Reflect.get(window, "__TAURI_INTERNALS__").invoke("plugin:event|emit", { event: "tiara:instrument", payload }), payload);
  await page.exposeFunction("editorPort", async (name: string, id: string, message: unknown) => {
    if (name === "dock_open") {
      const child = await page.context().newPage();
      children.push(child);
      windows.set(id, child);
      await setup(child);
      await child.exposeFunction("sendEditor", (payload: unknown) => emit(page, payload));
      await child.addInitScript(() => {
        const api = Reflect.get(window, "__TAURI_INTERNALS__");
        const invoke = api.invoke;
        api.invoke = (name: string, args: Record<string, unknown>) => name === "instrument_message"
          ? Reflect.get(window, "sendEditor")([args.id, args.message]) : invoke(name, args);
      });
      await child.goto(new URL("/?detached=" + id, page.url()).href);
    } else if (name === "instrument_message") { await emit(windows.get(id)!, [id, message]); }
    else { windows.delete(id); }
  });
  await page.evaluate(() => {
    const api = Reflect.get(window, "__TAURI_INTERNALS__");
    const invoke = api.invoke;
    api.invoke = (name: string, args: Record<string, unknown>) =>
      ["instrument_message", "dock_open", "dock_done"].includes(name)
        ? Reflect.get(window, "editorPort")(name, args.id, args.message) : invoke(name, args);
  });
  return { children, windows };
}

export async function moveSelectedTab(page: Page, destination = "main window") {
  await page.getByRole("button", { name: "Tab actions", exact: true }).click();
  await page.getByRole("menuitem", { name: "Move to " + destination, exact: true }).click();
}
