import type { Page } from "@playwright/test";

/** Load the per-test command fixture and the event transport in one ordered script. */
export async function mockTauri<Arg = void>(page: Page, fixture: (arg: Arg) => unknown, arg?: Arg)
{
  await page.addInitScript({ content:
    `(${fixture.toString()})(${JSON.stringify(arg)}); (${installEvents.toString()})();`,
  });
}

function installEvents()
{
  type Args = Record<string, unknown>;
  type Callback = (payload: unknown) => void;
  const tauri = window as unknown as {
    __TAURI_INTERNALS__: {
      invoke: (command: string, args?: Args) => Promise<unknown>;
      transformCallback: (callback?: Callback, once?: boolean) => number;
    };
    __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener: (event: string, id: number) => void };
  };
  const callbacks = new Map<number, Callback>();
  const events = new Map<number, string>();
  const { invoke } = tauri.__TAURI_INTERNALS__;
  let nextId = 0;
  tauri.__TAURI_INTERNALS__.transformCallback = (callback, once) =>
  {
    const id = ++nextId;
    callbacks.set(id, (data) =>
    {
      if (once) { callbacks.delete(id); }
      callback?.(data);
    });
    return id;
  };
  tauri.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: (_event, id) => { callbacks.delete(id); } };
  tauri.__TAURI_INTERNALS__.invoke = async (command, args) =>
  {
    switch (command)
    {
      case "plugin:event|listen": {
        const { event, handler } = args as { event: string; handler: number };
        events.set(handler, event);
        return handler;
      }
      case "plugin:event|unlisten": {
        const { eventId } = args as { eventId: number };
        events.delete(eventId);
        return;
      }
      case "plugin:event|emit": {
        const { event, payload } = args as { event: string; payload: unknown };
        for (const [id, name] of events)
        {
          if (name === event) { callbacks.get(id)?.({ event, id, payload }); }
        }
        return;
      }
      default: return invoke(command, args);
    }
  };
}
