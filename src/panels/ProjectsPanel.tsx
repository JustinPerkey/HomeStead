import { useCallback, useEffect, useState } from "react";

import { projects as projectApi, tasks as taskApi } from "../api";
import {
  contractorMid,
  duration,
  impactClass,
  money,
  statusLabel,
  statusPillClass,
} from "../format";
import { useGuard, type ErrorSink } from "../hooks";
import type { Project, Task } from "../types";
import { ShoppingList } from "./ShoppingList";
import { TaskDetail } from "./TaskDetail";

const CLOSED = new Set(["done", "skipped"]);

/** Project list on the left, the selected project's tasks and shopping list on
 *  the right — the same shape as the exported `projects/<slug>.md`. */
export function ProjectsPanel({
  onError,
  onStartSession,
}: {
  onError: ErrorSink;
  /** Work one task, or a whole project's worth, without bundling anything. */
  onStartSession: (taskIds: number[]) => void;
}) {
  const guard = useGuard(onError);
  const [projects, setProjects] = useState<Project[]>([]);
  const [tasks, setTasks] = useState<Task[]>([]);
  const [selectedId, setSelectedId] = useState<number | null>(null);
  const [name, setName] = useState("");
  // Bumped on every reload so the shopping lists pull again when a material
  // moves inside a task.
  const [version, setVersion] = useState(0);

  const refresh = useCallback(async () => {
    await guard(async () => {
      // One task read covers both the sidebar counts and the detail table.
      const [allProjects, allTasks] = await Promise.all([projectApi.list(), taskApi.list()]);
      setProjects(allProjects);
      setTasks(allTasks);
    });
    setVersion((n) => n + 1);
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
    <section className="split">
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
          <>
            <div className="sidebar__label">PROJECTS · {projects.length}</div>
            <ul className="sidebar__list">
              {projects.map((project) => {
                const mine = tasks.filter((task) => task.projectId === project.id);
                const open = mine.filter((task) => !CLOSED.has(task.status));
                const percent =
                  mine.length === 0
                    ? 0
                    : Math.round(((mine.length - open.length) / mine.length) * 100);

                return (
                  <li key={project.id}>
                    <button
                      className={
                        project.id === selectedId ? "sidebar__item is-active" : "sidebar__item"
                      }
                      onClick={() => setSelectedId(project.id)}
                    >
                      <span className="sidebar__top">
                        <span className="sidebar__name">{project.name}</span>
                        <span className="muted">{open.length} open</span>
                      </span>
                      <span className="muted">
                        {[project.room, project.status].filter(Boolean).join(" · ")}
                      </span>
                      <span className="meter">
                        <span className="meter__fill" style={{ width: `${percent}%` }} />
                      </span>
                    </button>
                  </li>
                );
              })}
            </ul>
          </>
        )}
      </aside>

      {selected ? (
        <ProjectDetail
          key={selected.id}
          project={selected}
          tasks={tasks.filter((task) => task.projectId === selected.id)}
          version={version}
          onError={onError}
          onChange={refresh}
          onStartSession={onStartSession}
        />
      ) : (
        <p className="empty">Pick a project, or make one.</p>
      )}
    </section>
  );
}

function ProjectDetail({
  project,
  tasks,
  version,
  onError,
  onChange,
  onStartSession,
}: {
  project: Project;
  tasks: Task[];
  version: number;
  onError: ErrorSink;
  onChange: () => Promise<void>;
  onStartSession: (taskIds: number[]) => void;
}) {
  const guard = useGuard(onError);
  const [title, setTitle] = useState("");
  const [openTaskId, setOpenTaskId] = useState<number | null>(null);

  async function addTask(event: React.FormEvent) {
    event.preventDefault();
    if (!title.trim()) return;
    if (await guard(() => taskApi.create({ title: title.trim(), projectId: project.id }))) {
      setTitle("");
      await onChange();
    }
  }

  const open = tasks.filter((task) => !CLOSED.has(task.status));
  const minutes = open.reduce((sum, task) => sum + (task.diyMinutes ?? 0), 0);
  const diy = open.reduce((sum, task) => sum + (task.diyCostCents ?? 0), 0);
  const savings = open.reduce((sum, task) => {
    const quote = contractorMid(task.contractorCostLowCents, task.contractorCostHighCents);
    return quote == null ? sum : sum + Math.max(0, quote - (task.diyCostCents ?? 0));
  }, 0);

  return (
    <div className="card card--flush detail">
      <div className="detail__head">
        <div>
          <h2>{project.name}</h2>
          <div className="muted" style={{ fontSize: 12, marginTop: 3 }}>
            {[project.room, project.status].filter(Boolean).join(" · ")}
          </div>
        </div>
        <div style={{ display: "flex", alignItems: "flex-start", gap: 26 }}>
          <dl className="stats">
            <div className="stat">
              <dt>Open</dt>
              <dd>{open.length}</dd>
            </div>
            <div className="stat">
              <dt>Hands-on</dt>
              <dd>{duration(minutes)}</dd>
            </div>
            <div className="stat">
              <dt>DIY</dt>
              <dd>{money(diy)}</dd>
            </div>
            {savings > 0 && (
              <div className="stat">
                <dt>Saves</dt>
                <dd style={{ color: "var(--good)" }}>{money(savings)}</dd>
              </div>
            )}
            {project.budgetCents != null && (
              <div className="stat">
                <dt>Budget</dt>
                <dd>{money(project.budgetCents)}</dd>
              </div>
            )}
          </dl>
          <button
            disabled={open.length === 0}
            title="A session over every open task in this project"
            onClick={() => onStartSession(open.map((task) => task.id))}
          >
            Work this project
          </button>
          <button
            className="ghost"
            onClick={async () => {
              if (await guard(() => projectApi.remove(project.id))) await onChange();
            }}
          >
            Delete
          </button>
        </div>
      </div>

      <div className="section-label">TASKS</div>

      {tasks.length === 0 ? (
        <div className="section-body">
          <p className="empty">No tasks here yet.</p>
        </div>
      ) : (
        <table className="table">
          <thead>
            <tr>
              <th>Task</th>
              <th>Impact</th>
              <th>Time</th>
              <th>DIY</th>
              <th>Status</th>
              <th />
            </tr>
          </thead>
          <tbody>
            {tasks.map((task) => (
              <TaskRows
                key={task.id}
                task={task}
                open={openTaskId === task.id}
                onToggle={() => setOpenTaskId(openTaskId === task.id ? null : task.id)}
                onError={onError}
                onChange={onChange}
                onStartSession={onStartSession}
              />
            ))}
          </tbody>
        </table>
      )}

      <div className="section-body" style={{ paddingTop: 14 }}>
        <form className="inline-form" onSubmit={addTask}>
          <input
            value={title}
            onChange={(e) => setTitle(e.currentTarget.value)}
            placeholder="Add a task to this project…"
          />
          <button type="submit">Add</button>
        </form>
      </div>

      <ShoppingList scope={{ projectId: project.id }} reloadToken={version} onError={onError} />
    </div>
  );
}

/** A task row plus, when expanded, its editor spanning the full table width. */
function TaskRows({
  task,
  open,
  onToggle,
  onError,
  onChange,
  onStartSession,
}: {
  task: Task;
  open: boolean;
  onToggle: () => void;
  onError: ErrorSink;
  onChange: () => Promise<void>;
  onStartSession: (taskIds: number[]) => void;
}) {
  const guard = useGuard(onError);

  return (
    <>
      <tr>
        <td>
          <button className="disclosure" onClick={onToggle} aria-expanded={open}>
            <span className="disclosure__caret">{open ? "▾" : "▸"}</span>
            <span>{task.title}</span>
            {task.permitRequired && <span className="tag tag--warn">permit</span>}
          </button>
        </td>
        <td className={impactClass(task.impact)}>{task.impact ?? "—"}</td>
        <td>{duration(task.diyMinutes)}</td>
        <td>{money(task.diyCostCents)}</td>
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
              if (await guard(() => taskApi.complete(task.id))) await onChange();
            }}
          >
            {task.status === "done" ? "Done" : "Complete"}
          </button>
        </td>
      </tr>
      {open && (
        <tr>
          <td colSpan={6} style={{ paddingTop: 0 }}>
            <TaskDetail task={task} onError={onError} onChange={onChange} />
          </td>
        </tr>
      )}
    </>
  );
}
