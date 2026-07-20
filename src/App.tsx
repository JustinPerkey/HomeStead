import { useCallback, useEffect, useState } from "react";

import { errorMessage, tasks as taskApi, tools as toolApi } from "./api";
import type { Task, Tool } from "./types";
import "./App.css";

type Tab = "tools" | "tasks";

function App() {
  const [tab, setTab] = useState<Tab>("tools");
  const [error, setError] = useState<string | null>(null);

  return (
    <main className="app">
      <header className="app__header">
        <h1>HomeStead</h1>
        <nav className="tabs">
          <button
            className={tab === "tools" ? "tab tab--active" : "tab"}
            onClick={() => setTab("tools")}
          >
            Tools
          </button>
          <button
            className={tab === "tasks" ? "tab tab--active" : "tab"}
            onClick={() => setTab("tasks")}
          >
            Tasks
          </button>
        </nav>
      </header>

      {error && (
        <div className="banner banner--error" role="alert">
          {error}
          <button className="banner__dismiss" onClick={() => setError(null)}>
            ×
          </button>
        </div>
      )}

      {tab === "tools" ? <ToolsPanel onError={setError} /> : <TasksPanel onError={setError} />}
    </main>
  );
}

function ToolsPanel({ onError }: { onError: (message: string | null) => void }) {
  const [items, setItems] = useState<Tool[]>([]);
  const [query, setQuery] = useState("");
  const [name, setName] = useState("");

  const refresh = useCallback(
    async (search: string) => {
      try {
        setItems(await toolApi.list(search || undefined));
        onError(null);
      } catch (err) {
        onError(errorMessage(err));
      }
    },
    [onError],
  );

  // Debounce so each keystroke in the search box doesn't hit the database.
  useEffect(() => {
    const timer = setTimeout(() => void refresh(query), 150);
    return () => clearTimeout(timer);
  }, [query, refresh]);

  async function addTool(event: React.FormEvent) {
    event.preventDefault();
    if (!name.trim()) return;
    try {
      await toolApi.create({ name: name.trim() });
      setName("");
      await refresh(query);
    } catch (err) {
      onError(errorMessage(err));
    }
  }

  async function removeTool(id: number) {
    try {
      await toolApi.remove(id);
      await refresh(query);
    } catch (err) {
      onError(errorMessage(err));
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
                  {[tool.brand, tool.modelNumber, tool.storageLocation]
                    .filter(Boolean)
                    .join(" · ")}
                </span>
              </div>
              <button className="ghost" onClick={() => removeTool(tool.id)}>
                Delete
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

function TasksPanel({ onError }: { onError: (message: string | null) => void }) {
  const [items, setItems] = useState<Task[]>([]);
  const [title, setTitle] = useState("");

  const refresh = useCallback(async () => {
    try {
      setItems(await taskApi.list({ topLevelOnly: true }));
      onError(null);
    } catch (err) {
      onError(errorMessage(err));
    }
  }, [onError]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  async function addTask(event: React.FormEvent) {
    event.preventDefault();
    if (!title.trim()) return;
    try {
      await taskApi.create({ title: title.trim() });
      setTitle("");
      await refresh();
    } catch (err) {
      onError(errorMessage(err));
    }
  }

  async function complete(id: number) {
    try {
      await taskApi.complete(id);
      await refresh();
    } catch (err) {
      onError(errorMessage(err));
    }
  }

  return (
    <section className="panel">
      <div className="panel__bar">
        <form className="inline-form" onSubmit={addTask}>
          <input
            value={title}
            onChange={(e) => setTitle(e.currentTarget.value)}
            placeholder="Add a task…"
          />
          <button type="submit">Add</button>
        </form>
      </div>

      {items.length === 0 ? (
        <p className="empty">Nothing on the list. Enjoy it while it lasts.</p>
      ) : (
        <ul className="list">
          {items.map((task) => (
            <li key={task.id} className="list__row">
              <div>
                <strong>{task.title}</strong>
                <span className="muted">
                  {[task.room, task.dueDate && `due ${task.dueDate}`, task.status]
                    .filter(Boolean)
                    .join(" · ")}
                </span>
              </div>
              <button className="ghost" onClick={() => complete(task.id)}>
                Complete
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

export default App;
