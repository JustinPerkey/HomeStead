import { useCallback, useEffect, useState } from "react";

import { tasks as taskApi } from "../api";
import { costRange, duration, money } from "../format";
import { useGuard, type ErrorSink } from "../hooks";
import type { Task } from "../types";

/** Every top-level task, project or not — the flat list, for when you just
 *  want to see what's outstanding. */
export function TasksPanel({ onError }: { onError: ErrorSink }) {
  const guard = useGuard(onError);
  const [items, setItems] = useState<Task[]>([]);
  const [title, setTitle] = useState("");

  const refresh = useCallback(async () => {
    await guard(async () => setItems(await taskApi.list({ topLevelOnly: true })));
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
                {task.permitRequired && <span className="tag tag--warn">permit</span>}
                <span className="muted">
                  {[
                    task.room,
                    task.dueDate && `due ${task.dueDate}`,
                    task.impact && `impact ${task.impact}`,
                    task.diyMinutes != null && duration(task.diyMinutes),
                    task.diyCostCents != null && money(task.diyCostCents),
                    costRange(task.contractorCostLowCents, task.contractorCostHighCents) !== "—" &&
                      `vs ${costRange(task.contractorCostLowCents, task.contractorCostHighCents)}`,
                    task.status,
                  ]
                    .filter(Boolean)
                    .join(" · ")}
                </span>
              </div>
              <button
                className="ghost"
                onClick={async () => {
                  if (await guard(() => taskApi.complete(task.id))) await refresh();
                }}
              >
                Complete
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
