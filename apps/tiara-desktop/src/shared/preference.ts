// Mirror a setting across WebViews while keeping same-window subscribers
// synchronized if local storage is unavailable.
export function preference<T extends string>(key: string, parse: (value: string | null) => T)
{
  function read()
  {
    try { return parse(window.localStorage.getItem(key)); }
    catch { return parse(null); }
  }

  let current = read();
  const listeners = new Set<() => void>();
  function publish(value: T)
  {
    if (current === value) { return; }
    current = value;
    for (const listener of listeners) { listener(); }
  }
  function onStorage(event: StorageEvent)
  {
    if (event.key === key || event.key === null) { publish(read()); }
  }
  function subscribe(notify: () => void)
  {
    if (!listeners.size) { window.addEventListener("storage", onStorage); }
    listeners.add(notify);
    return () =>
    {
      listeners.delete(notify);
      if (!listeners.size) { window.removeEventListener("storage", onStorage); }
    };
  }
  function set(value: T)
  {
    try { window.localStorage.setItem(key, value); }
    catch { /* The active session still uses this selection. */ }
    publish(value);
  }
  return { subscribe, snapshot: () => current, set };
}
