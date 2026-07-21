import { useCallback, useEffect, useState } from "react";

import { materials as materialApi, session as sessionApi, tasks as taskApi } from "../api";
import { duration, money, skill } from "../format";
import { useGuard, type ErrorSink } from "../hooks";
import type { SessionTask, WorkSession } from "../types";
import { StepGuide } from "./StepGuide";

/** The sheet you actually work from: what has to be true before you start,
 *  what to carry in, what to buy, then the instructions in order.
 *
 *  Tick marks live here and nowhere else — a session is derived, not stored, so
 *  the only thing closing the window costs you is the checkboxes. Finishing a
 *  task is the one action that writes back. */
export function WorkSessionView({
  taskIds,
  onClose,
  onError,
  onChange,
}: {
  taskIds: number[];
  onClose: () => void;
  onError: ErrorSink;
  /** Completing a task from here moves every other list. */
  onChange: () => Promise<void>;
}) {
  const guard = useGuard(onError);
  const [sheet, setSheet] = useState<WorkSession | null>(null);
  const [gathered, setGathered] = useState<Set<number>>(new Set());
  const [done, setDone] = useState<Set<number>>(new Set());

  const key = taskIds.join(",");
  const refresh = useCallback(async () => {
    await guard(async () => setSheet(await sessionApi.build(key.split(",").map(Number))));
  }, [guard, key]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  // Escape closes, the way any other window would.
  useEffect(() => {
    function onKey(event: KeyboardEvent) {
      if (event.key === "Escape") onClose();
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  function toggle(set: Set<number>, id: number, apply: (next: Set<number>) => void) {
    const next = new Set(set);
    if (!next.delete(id)) next.add(id);
    apply(next);
  }

  async function complete(task: SessionTask) {
    if (await guard(() => taskApi.complete(task.id))) {
      await onChange();
      await refresh();
    }
  }

  if (!sheet) return null;

  const stepsDone = sheet.tasks
    .flatMap((task) => task.steps)
    .filter((step) => done.has(step.id)).length;
  const progress = sheet.totalSteps > 0 ? Math.round((stepsDone / sheet.totalSteps) * 100) : 0;
  const toBuy = sheet.materials.filter((line) => !line.checked);

  return (
    <div className="session" role="dialog" aria-modal="true" aria-label="Work session">
      <div className="session__sheet">
        <header className="session__head">
          <div>
            <div className="session__label">WORK SESSION</div>
            <h2>
              {sheet.tasks.length} task{sheet.tasks.length === 1 ? "" : "s"} ·{" "}
              {duration(sheet.totalMinutes)}
            </h2>
          </div>
          <div className="session__progress">
            <div className="meter">
              <div className="meter__fill" style={{ width: `${progress}%` }} />
            </div>
            <span className="muted">
              {stepsDone} of {sheet.totalSteps} steps
            </span>
          </div>
          <button className="ghost" onClick={onClose}>
            Close
          </button>
        </header>

        <div className="session__body">
          {(sheet.preconditions.length > 0 || sheet.permits.length > 0) && (
            <section className="callout callout--warn">
              <strong>Before you start</strong>
              <ul>
                {sheet.permits.length > 0 && (
                  <li>Permit required: {sheet.permits.join(", ")}</li>
                )}
                {sheet.preconditions.map((entry) => (
                  <li key={entry.bundle}>
                    <strong>{entry.bundle}</strong>
                    {entry.text ? ` — ${entry.text}` : ""}
                    {entry.setupMinutes != null && ` (${duration(entry.setupMinutes)} setup)`}
                  </li>
                ))}
              </ul>
            </section>
          )}

          <section>
            <div className="section-label section-label--ruled">
              GATHER
              {sheet.tools.length > 0 && ` · ${gathered.size} of ${sheet.tools.length}`}
            </div>
            <div className="section-body">
              {sheet.tools.length === 0 ? (
                <p className="muted">
                  No tools linked to these tasks yet. Add them on a task's Tools list and they'll
                  show up here next time.
                </p>
              ) : (
                <div className="buy">
                  {sheet.tools.map((tool) => (
                    <label
                      key={tool.id}
                      className={gathered.has(tool.id) ? "buy__line is-checked" : "buy__line"}
                    >
                      <input
                        type="checkbox"
                        checked={gathered.has(tool.id)}
                        aria-label={`Got ${tool.name}`}
                        onChange={() => toggle(gathered, tool.id, setGathered)}
                      />
                      <span className="buy__name">
                        {tool.name}
                        {tool.taskIds.length > 1 && (
                          <span className="tag">{tool.taskIds.length} tasks</span>
                        )}
                      </span>
                      <span className="buy__qty">
                        {[tool.brand, tool.platform].filter(Boolean).join(" · ") || "—"}
                      </span>
                      <span className="buy__price">{tool.storageLocation ?? "—"}</span>
                    </label>
                  ))}
                </div>
              )}
            </div>
          </section>

          {toBuy.length > 0 && (
            <section>
              <div className="section-label section-label--ruled">
                PICK UP ON THE WAY · {toBuy.length}
              </div>
              <div className="section-body">
                <div className="buy">
                  {toBuy.map((line) => (
                    <label key={line.materialIds.join("-")} className="buy__line">
                      <input
                        type="checkbox"
                        checked={false}
                        aria-label={`Got ${line.name}`}
                        onChange={async () => {
                          if (await guard(() => materialApi.check(line.materialIds, true))) {
                            await refresh();
                            await onChange();
                          }
                        }}
                      />
                      <span className="buy__name">{line.name}</span>
                      <span className="buy__qty">
                        {line.quantity} {line.unit}
                        {line.vendor ? ` · ${line.vendor}` : ""}
                      </span>
                      <span className="buy__price">{line.total}</span>
                    </label>
                  ))}
                </div>
                <div className="buy__total">
                  <span className="muted">Still to buy</span>
                  <strong>
                    {money(toBuy.reduce((sum, line) => sum + line.totalCents, 0))}
                  </strong>
                </div>
              </div>
            </section>
          )}

          {sheet.tasks.map((task, index) => (
            <section key={task.id} className="session__task">
              <div className="section-label section-label--ruled">
                <span className="step-num">{index + 1}</span> {task.title.toUpperCase()}
                {task.project && <span className="muted"> · {task.project}</span>}
              </div>
              <div className="section-body">
                <div className="row">
                  <dl className="stats">
                    <div className="stat">
                      <dt>Time</dt>
                      <dd>{duration(task.minutes)}</dd>
                    </div>
                    <div className="stat">
                      <dt>Skill</dt>
                      <dd>{skill(task.skillLevel)}</dd>
                    </div>
                  </dl>
                  <button
                    className="row__spacer"
                    disabled={task.status === "done"}
                    onClick={() => void complete(task)}
                  >
                    {task.status === "done" ? "Done" : "Mark done"}
                  </button>
                </div>

                {task.notes && <p className="muted">{task.notes}</p>}

                {task.steps.length === 0 ? (
                  <p className="muted">
                    No walkthrough for this one. Ask for one below, or write the steps on the task.
                  </p>
                ) : (
                  <ol className="steps steps--run">
                    {task.steps.map((step) => (
                      <li key={step.id} className={done.has(step.id) ? "is-done" : undefined}>
                        <input
                          type="checkbox"
                          checked={done.has(step.id)}
                          aria-label={step.instruction}
                          onChange={() => toggle(done, step.id, setDone)}
                        />
                        <div className="steps__body">
                          <span>{step.instruction}</span>
                          {step.minutes != null && (
                            <span className="muted">{duration(step.minutes)}</span>
                          )}
                          {step.warning && <p className="callout callout--warn">⚠ {step.warning}</p>}
                        </div>
                      </li>
                    ))}
                  </ol>
                )}

                <StepGuide
                  taskId={task.id}
                  taskTitle={task.title}
                  hasSteps={task.steps.length > 0}
                  onError={onError}
                  onApplied={async () => {
                    // Ticks are keyed by step id and the old rows are gone, so
                    // they'd point at nothing. Clear them with the rewrite.
                    setDone(new Set());
                    await refresh();
                    await onChange();
                  }}
                />
              </div>
            </section>
          ))}
        </div>
      </div>
    </div>
  );
}
