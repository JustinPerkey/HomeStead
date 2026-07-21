import { useCallback, useEffect, useState } from "react";

import { projects as projectApi, tasks as taskApi } from "../api";
import {
  costRange,
  duration,
  impactClass,
  money,
  statusLabel,
  statusPillClass,
} from "../format";
import { useGuard, type ErrorSink } from "../hooks";
import type { Project, Task } from "../types";

const CLOSED = new Set(["done", "skipped"]);

type Filter = "all" | "open" | "high" | "blocked";

const FILTERS: { id: Filter; label: string; keep: (task: Task) => boolean }[] = [
  { id: "all", label: "All", keep: () => true },
  { id: "open", label: "Open", keep: (task) => !CLOSED.has(task.status) },
  {
    id: "high",
    label: "High-impact",
    keep: (task) => !CLOSED.has(task.status) && (task.impact ?? 0) >= 4,
  },
  { id: "blocked", label: "Blocked", keep: (task) => task.status === "blocked" },
];

/** Every top-level task, project or not — the flat list, for when you just
 *  want to see what's outstanding. Ranked by impact, since that's the question
 *  the list is usually answering. */
export function TasksPanel({
  onError,
  onStartSession,
}: {
  onError: ErrorSink;
  /** Hand the ticked tasks off to the work-session sheet. */
  onStartSession: (taskIds: number[]) => void;
}) {
  const guard = useGuard(onError);
  const [items, setItems] = useState<Task[]>([]);
  const [projects, setProjects] = useState<Project[]>([]);
  const [filter, setFilter] = useState<Filter>("all");
  const [title, setTitle] = useState("");
  const [picked, setPicked] = useState<Set<number>>(new Set());

  const refresh = useCallback(async () => {
    await guard(async () => {
      const [tasks, allProjects] = await Promise.all([
        taskApi.list({ topLevelOnly: true }),
        projectApi.list(),
      ]);
      setItems(tasks);
      setProjects(allProjects);
    });
  }, [guard]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  async function addTask(event: React.FormEvent) {
    event.preventDefault();
    if (!title.trim()) return;
    if (await guard(() => taskApi.create({ title: title.trim() }))) {
      setTitle("");
      await refresh();
    }
  }

  function pick(id: number) {
    setPicked((current) => {
      const next = new Set(current);
      if (!next.delete(id)) next.add(id);
      return next;
    });
  }

  const names = new Map(projects.map((project) => [project.id, project.name]));
  const active = FILTERS.find((entry) => entry.id === filter) ?? FILTERS[0];
  const ranked = items.slice().sort((a, b) => (b.impact ?? 0) - (a.impact ?? 0));
  const rows = ranked.filter(active.keep);

  // The sheet reads top to bottom in the order shown, so send the ticked tasks
  // in the list's order rather than the order they were clicked. Ranked, not
  // filtered: switching filters shouldn't quietly drop something you picked.
  const chosen = ranked.filter((task) => picked.has(task.id)).map((task) => task.id);

  return (
    <section className="panel">
      <div className="panel__bar">
        <form className="inline-form" onSubmit={addTask} style={{ flex: "1 1 20rem" }}>
          <input
            value={title}
            onChange={(e) => setTitle(e.currentTarget.value)}
            placeholder="Add a task…"
          />
          <button type="submit">Add</button>
        </form>
        <button disabled={chosen.length === 0} onClick={() => onStartSession(chosen)}>
          Start session{chosen.length > 0 && ` · ${chosen.length}`}
        </button>
      </div>

      <div className="card card--flush">
        <div className="row" style={{ gap: 8 }}>
          {FILTERS.map((entry) => (
            <button
              key={entry.id}
              className={entry.id === filter ? "chip is-active" : "chip"}
              onClick={() => setFilter(entry.id)}
            >
              {entry.label} · {items.filter(entry.keep).length}
            </button>
          ))}
          <span className="muted row__spacer" style={{ fontSize: 11 }}>
            sort: impact ↓
          </span>
        </div>

        {rows.length === 0 ? (
          <div className="section-body">
            <p className="empty">Nothing on the list. Enjoy it while it lasts.</p>
          </div>
        ) : (
          <table className="table">
            <thead>
              <tr>
                <th className="tick" />
                <th>Task</th>
                <th>Project</th>
                <th>Impact</th>
                <th>Time</th>
                <th>DIY</th>
                <th>Contractor</th>
                <th>Status</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {rows.map((task) => (
                <tr key={task.id} className={CLOSED.has(task.status) ? "is-muted" : undefined}>
                  <td className="tick">
                    <input
                      type="checkbox"
                      checked={picked.has(task.id)}
                      aria-label={`Work on ${task.title}`}
                      onChange={() => pick(task.id)}
                    />
                  </td>
                  <td>
                    {task.title}
                    {task.permitRequired && <span className="tag tag--warn">permit</span>}
                  </td>
                  <td className="muted">
                    {(task.projectId != null && names.get(task.projectId)) || "—"}
                  </td>
                  <td className={impactClass(task.impact)}>{task.impact ?? "—"}</td>
                  <td>{duration(task.diyMinutes)}</td>
                  <td>{money(task.diyCostCents)}</td>
                  <td className="muted">
                    {costRange(task.contractorCostLowCents, task.contractorCostHighCents)}
                  </td>
                  <td>
                    <span className={statusPillClass(task.status)}>{statusLabel(task.status)}</span>
                  </td>
                  <td style={{ textAlign: "right" }}>
                    <button
                      className="ghost"
                      title="Open a session for just this task"
                      disabled={CLOSED.has(task.status)}
                      onClick={() => onStartSession([task.id])}
                    >
                      Work
                    </button>
                    <button
                      className="ghost"
                      disabled={task.status === "done"}
                      onClick={async () => {
                        if (await guard(() => taskApi.complete(task.id))) await refresh();
                      }}
                    >
                      Complete
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>
    </section>
  );
}
