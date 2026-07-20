import { useCallback, useEffect, useState } from "react";

import { tools as toolApi } from "../api";
import { useGuard, type ErrorSink } from "../hooks";
import type { Tool } from "../types";

export function ToolsPanel({ onError }: { onError: ErrorSink }) {
  const guard = useGuard(onError);
  const [items, setItems] = useState<Tool[]>([]);
  const [query, setQuery] = useState("");
  const [name, setName] = useState("");

  const refresh = useCallback(
    async (search: string) => {
      await guard(async () => setItems(await toolApi.list(search || undefined)));
    },
    [guard],
  );

  // Debounce so each keystroke in the search box doesn't hit the database.
  useEffect(() => {
    const timer = setTimeout(() => void refresh(query), 150);
    return () => clearTimeout(timer);
  }, [query, refresh]);

  async function addTool(event: React.FormEvent) {
    event.preventDefault();
    if (!name.trim()) return;
    if (await guard(() => toolApi.create({ name: name.trim() }))) {
      setName("");
      await refresh(query);
    }
  }

  return (
    <section className="panel">
      <div className="panel__bar">
        <input
          className="search"
          value={query}
          onChange={(e) => setQuery(e.currentTarget.value)}
          placeholder="Search name, brand, model, category…"
        />
        <form className="inline-form" onSubmit={addTool}>
          <input
            value={name}
            onChange={(e) => setName(e.currentTarget.value)}
            placeholder="Add a tool…"
          />
          <button type="submit">Add</button>
        </form>
      </div>

      {items.length === 0 ? (
        <p className="empty">No tools yet. Add the first one above.</p>
      ) : (
        <ul className="list">
          {items.map((tool) => (
            <li key={tool.id} className="list__row">
              <div>
                <strong>{tool.name}</strong>
                <span className="muted">
                  {[tool.brand, tool.modelNumber, tool.storageLocation].filter(Boolean).join(" · ")}
                </span>
              </div>
              <button
                className="ghost"
                onClick={async () => {
                  if (await guard(() => toolApi.remove(tool.id))) await refresh(query);
                }}
              >
                Delete
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
