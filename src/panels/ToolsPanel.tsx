import { useCallback, useEffect, useState } from "react";

import { tools as toolApi } from "../api";
import { Icon } from "../icons";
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
        <p className="empty">
          {query ? "Nothing matches that." : "No tools yet. Add the first one above."}
        </p>
      ) : (
        <div className="tool-grid">
          {items.map((tool) => (
            <div key={tool.id} className="card">
              <div className="tool-card__head">
                <span className="tool-card__name">{tool.name}</span>
                {tool.quantity > 1 && <span className="pill pill--accent">×{tool.quantity}</span>}
              </div>

              <div className="muted" style={{ fontSize: 11, marginTop: -6 }}>
                {[tool.category, tool.brand, tool.modelNumber].filter(Boolean).join(" · ") ||
                  "uncategorized"}
              </div>

              <div className="tool-card__where">
                <Icon name="pin" size={13} />
                {tool.storageLocation ?? "no home yet"}
              </div>

              <div className="card__foot">
                <button
                  className="ghost"
                  onClick={async () => {
                    if (await guard(() => toolApi.remove(tool.id))) await refresh(query);
                  }}
                >
                  Delete
                </button>
              </div>
            </div>
          ))}
        </div>
      )}
    </section>
  );
}
