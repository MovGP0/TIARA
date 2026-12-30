import { useLayoutEffect, useRef, type ReactNode } from "react";
import { Icon } from "../Icon";

export interface SettingsPage {
  title: string;
  rows: { keywords: string; control: ReactNode }[];
}

interface Props {
  pages: SettingsPage[];
  page: string;
  query: string;
  select: (page: string) => void;
  search: (query: string) => void;
}

export function SettingsBrowser({ pages, page, query, select, search }: Props)
{
  const viewport = useRef<HTMLDivElement>(null);
  const words = query.toLowerCase().trim().split(/\s+/).filter(Boolean);
  const results = pages.map(({ title, rows }) => {
    const matches = rows.map(row => {
      const text = (title + " " + row.keywords).toLowerCase();
      return words.every(word => text.includes(word));
    });
    return { title, rows, matches };
  }).filter(section => section.matches.some(Boolean));
  const visible = results.filter(section => !page || section.title === page);
  const selected = results.findIndex(section => section.title === page);
  const count = results.reduce((sum, section) => sum + section.matches.filter(Boolean).length, 0);
  const searching = words.length > 0;
  useLayoutEffect(() => {
    const panel = viewport.current!;
    panel.scrollTop = 0;
    panel.querySelector("[data-search-match]")?.scrollIntoView({ block: "nearest" });
    panel.closest(".settings-browser")?.querySelector('[aria-current="true"]')?.scrollIntoView({ block: "nearest" });
  }, [page, query]);

  return <div className="settings-browser">
    <div className="settings-index">
      <label className="settings-search"><Icon name="search" />
        <input type="search" placeholder="Search settings" aria-label="Search settings" value={query}
          onChange={event => search(event.target.value)} onKeyDown={event => {
            if (event.nativeEvent.isComposing) { return; }
            if (event.key === "Enter") {
              event.preventDefault();
              const match = viewport.current?.querySelector("[data-search-match]") ?? viewport.current;
              match?.querySelector<HTMLElement>("input:enabled, select:enabled, button:enabled")?.focus();
            }
            if (event.key === "ArrowDown" || event.key === "ArrowUp") {
              event.preventDefault();
              if (!results.length) { return; }
              const next = event.key === "ArrowDown" ? selected + 1 : selected <= 0 ? results.length - 1 : selected - 1;
              select(results[next % results.length].title);
            }
          }} />
      </label>
      <nav aria-label="Settings categories">
        <button type="button" aria-current={!page} onClick={() => select("")}>
          {searching ? "All matches" : "All settings"}
          {searching && <span aria-live="polite">{count}</span>}
        </button>
        {results.map(({ title, matches }) => <button key={title} type="button"
          aria-current={page === title} onClick={() => select(title)}>
          {title}{searching && <span>{matches.filter(Boolean).length}</span>}
        </button>)}
      </nav>
    </div>
    <div className="settings-pages" ref={viewport}>
      {!visible.length && <div role="status"><h3>No matching settings</h3>
        <button type="button" onClick={() => search("")}>Clear search</button></div>}
      {visible.map(({ title, rows, matches }) => <section key={title} aria-label={title}>
        <h3>{title}</h3>
        {rows.map(({ control, keywords }, index) =>
          <div className="setting-row" key={keywords} data-search-match={searching && matches[index] || undefined}>
            {control}
          </div>)}
      </section>)}
    </div>
  </div>;
}
