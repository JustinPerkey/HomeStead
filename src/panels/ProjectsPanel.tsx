import { useCallback, useEffect, useState } from "react";

import { projects as projectApi, tasks as taskApi } from "../api";
import { costRange, duration, money } from "../format";
import { useGuard, type ErrorSink } from "../hooks";
import type { Project, Task } from "../types";
import { ShoppingList } from "./ShoppingList";
import { TaskDetail } from "./TaskDetail";

/** Project list on the left, the selected project's tasks and shopping list on
 *  the right — the same shape as the exported `projects/<slug>.md`. */
export function ProjectsPanel({ onError }: { onError: ErrorSink }) {
  const guard = useGuard(onError);
  const [projects, setProjects] = useState<Project[]>([]);
  const [selectedId, setSelectedId] = useState<number | null>(null);
  const [name, setName] = useState("");

  const refresh = useCallback(async () => {
    await guard(async () => setProjects(await projectApi.list()));
  }, [guard]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  // Follow the data: pick the first project on load, and drop a selection that
  // no longer exists after a delete.
  useEffect(() => {
    if (projects.length === 0) {
      setSelectedId(null);
    } else if (!projects.some((project) => project.id === selectedId)) {
      setSelectedId(projects[0].id);
    }
  }, [projects, selectedId]);

  async function addProject(event: React.FormEvent) {
    event.preventDefault();
    if (!name.trim()) return;
    if (await guard(() => projectApi.create({ name: name.trim() }))) {
      setName("");
      await refresh();
    }
  }

  const selected = projects.find((project) => project.id === selectedId) ?? null;

  return (
    <section className="panel panel--split">
      <aside className="sidebar">
        <form className="inline-form" onSubmit={addProject}>
          <input
            value={name}
            onChange={(e) => setName(e.currentTarget.value)}
            placeholder="New project…"
          />
          <button type="submit">Add</button>
        </form>

        {projects.length === 0 ? (
          <p className="empty">No projects yet.</p>
        ) : (
          <ul className="sidebar__list">
            {projects.map((project) => (
              <li key={project.id}>
                <button
                  className={project.id === selectedId ? "sidebar__item is-active" : "sidebar__item"}
                  onClick={() => setSelectedId(project.id)}
                >
                  <strong>{project.name}</strong>
                  <span className="muted">{[project.room, project.status].filter(Boolean).join(" · ")}</span>
                </button>
              </li>
            ))}
          </ul>
        )}
      </aside>

      {selected ? (
        <ProjectDetail
          key={selected.id}
          project={selected}
          onError={onError}
          onProjectsChanged={refresh}
        />
      ) : (
        <p className="empty">Pick a project, or make one.</p>
      )}
    </section>
  );
}

function ProjectDetail({
  project,
  onError,
  onProjectsChanged,
}: {
  project: Project;
  onError: ErrorSink;
  onProjectsChanged: () => Promise<void>;
}) {
  const guard = useGuard(onError);
  const [tasks, setTasks] = useState<Task[]>([]);
  const [title, setTitle] = useState("");
  const [openTaskId, setOpenTaskId] = useState<number | null>(null);
  // Bumped on every reload so the shopping lists below pull again when a
  // material is added or removed inside a task.
  const [version, setVersion] = useState(0);

  const refresh = useCallback(async () => {
    await guard(async () => setTasks(await taskApi.list({ projectId: project.id })));
    setVersion((n) => n + 1);
  }, [guard, project.id]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  async function addTask(event: React.FormEvent) {
    event.preventDefault();
    if (!title.trim()) return;
    if (await guard(() => taskApi.create({ title: title.trim(), projectId: project.id }))) {
      setTitle("");
      await refresh();
    }
  }

  const open = tasks.filter((task) => task.status !== "done" && task.status !== "skipped");
  const minutes = open.reduce((sum, task) => sum + (task.diyMinutes ?? 0), 0);
  const diy = open.reduce((sum, task) => sum + (task.diyCostCents ?? 0), 0);

  return (
    <div className="detail">
      <div className="detail__head">
        <h2>{project.name}</h2>
        <button
          className="ghost"
          onClick={async () => {
            if (await guard(() => projectApi.remove(project.id))) await onProjectsChanged();
          }}
        >
          Delete project
        </button>
      </div>

      <dl className="stats">
        <div className="stat">
          <dt>Open tasks</dt>
          <dd>{open.length}</dd>
        </div>
        <div className="stat">
          <dt>Hands-on</dt>
          <dd>{duration(minutes)}</dd>
        </div>
        <div className="stat">
          <dt>DIY cost</dt>
          <dd>{money(diy)}</dd>
        </div>
        {project.budgetCents != null && (
          <div className="stat">
            <dt>Budget</dt>
            <dd>{money(project.budgetCents)}</dd>
          </div>
        )}
      </dl>

      <ShoppingList
        scope={{ projectId: project.id }}
        reloadToken={version}
        onError={onError}
      />

      <form className="inline-form" onSubmit={addTask}>
        <input
          value={title}
          onChange={(e) => setTitle(e.currentTarget.value)}
          placeholder="Add a task to this project…"
        />
        <button type="submit">Add</button>
      </form>

      {tasks.length === 0 ? (
        <p className="empty">No tasks here yet.</p>
      ) : (
        <ul className="list">
          {tasks.map((task) => (
            <li key={task.id} className="list__block">
              <div className="list__row">
                <button
                  className="disclosure"
                  onClick={() => setOpenTaskId(openTaskId === task.id ? null : task.id)}
                  aria-expanded={openTaskId === task.id}
                >
                  <span className="disclosure__caret">{openTaskId === task.id ? "▾" : "▸"}</span>
                  <strong>{task.title}</strong>
                  <span className="muted">
                    {[
                      task.impact && `impact ${task.impact}`,
                      duration(task.diyMinutes) !== "—" && duration(task.diyMinutes),
                      task.diyCostCents != null && money(task.diyCostCents),
                      costRange(task.contractorCostLowCents, task.contractorCostHighCents) !== "—" &&
                        `vs ${costRange(task.contractorCostLowCents, task.contractorCostHighCents)}`,
                    ]
                      .filter(Boolean)
                      .join(" · ")}
                  </span>
                </button>
                <button className="ghost" onClick={() => void guard(() => taskApi.complete(task.id)).then(refresh)}>
                  {task.status === "done" ? "Done" : "Complete"}
                </button>
              </div>

              {openTaskId === task.id && (
                <TaskDetail task={task} onError={onError} onChange={refresh} />
              )}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
