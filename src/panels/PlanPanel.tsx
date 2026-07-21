import { useCallback, useEffect, useState } from "react";

import { bundles as bundleApi } from "../api";
import { duration, impactClass, money, skill } from "../format";
import { useGuard, type ErrorSink } from "../hooks";
import type { AccessBundle, BundlePlan, Task } from "../types";
import { ShoppingList } from "./ShoppingList";

/** The reason the app exists: everything you can knock out in one trip, once
 *  the ceiling is open or the water is off. */
export function PlanPanel({
  onError,
  onStartSession,
}: {
  onError: ErrorSink;
  /** A bundle is already a session: its ranked tasks, in that order. */
  onStartSession: (taskIds: number[]) => void;
}) {
  const guard = useGuard(onError);
  const [plans, setPlans] = useState<BundlePlan[]>([]);
  const [loose, setLoose] = useState<Task[]>([]);
  // `plan()` only returns bundles that have open work, so an empty one would
  // be invisible and unassignable. The full list drives the picker.
  const [allBundles, setAllBundles] = useState<AccessBundle[]>([]);
  const [name, setName] = useState("");
  const [openIds, setOpenIds] = useState<Set<number>>(new Set());

  const refresh = useCallback(async () => {
    await guard(async () => {
      const [plan, unbundled, all] = await Promise.all([
        bundleApi.plan(),
        bundleApi.unbundled(),
        bundleApi.list(),
      ]);
      setPlans(plan);
      setLoose(unbundled);
      setAllBundles(all);
      // The trip worth taking next opens on arrival; the rest stay collapsed.
      setOpenIds((current) =>
        current.size === 0 && plan.length > 0 ? new Set([plan[0].bundle.id]) : current,
      );
    });
  }, [guard]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  async function addBundle(event: React.FormEvent) {
    event.preventDefault();
    if (!name.trim()) return;
    if (await guard(() => bundleApi.create({ name: name.trim() }))) {
      setName("");
      await refresh();
    }
  }

  function toggle(id: number) {
    setOpenIds((current) => {
      const next = new Set(current);
      if (!next.delete(id)) next.add(id);
      return next;
    });
  }

  const planned = new Set(plans.map((plan) => plan.bundle.id));
  const empty = allBundles.filter((bundle) => !planned.has(bundle.id));

  return (
    <section className="panel">
      <div className="panel__bar">
        <p className="lede">
          Each card is a <strong>batch of tasks that share the same setup</strong> — "while the wall
          is open," "while the power's off." Do them in one trip and pay that access cost once.
        </p>
        <form className="inline-form" onSubmit={addBundle}>
          <input
            value={name}
            onChange={(e) => setName(e.currentTarget.value)}
            placeholder="New bundle, e.g. Hall bath ceiling open…"
          />
          <button type="submit">Add</button>
        </form>
      </div>

      {plans.length === 0 ? (
        <p className="empty">
          No bundles with open work yet. Make one above, then add tasks to it.
        </p>
      ) : (
        plans.map((plan) => (
          <BundleCard
            key={plan.bundle.id}
            plan={plan}
            open={openIds.has(plan.bundle.id)}
            onToggle={() => toggle(plan.bundle.id)}
            onError={onError}
            onChange={refresh}
            onStartSession={onStartSession}
          />
        ))
      )}

      {empty.length > 0 && (
        <p className="empty">Waiting for work: {empty.map((bundle) => bundle.name).join(", ")}</p>
      )}

      {loose.length > 0 && (
        <div className="card">
          <h3 className="card__title">Not grouped yet</h3>
          <p className="muted" style={{ fontSize: 12 }}>
            These have nothing to be batched with. Put one in a bundle so it surfaces next time
            that part of the house is open — or just work it on its own.
          </p>
          <ul className="list">
            {loose.map((task) => (
              <li key={task.id} className="list__row">
                <div>
                  <strong>{task.title}</strong>
                  <span className="muted">
                    {[task.room, task.impact && `impact ${task.impact}`].filter(Boolean).join(" · ")}
                  </span>
                </div>
                <div className="row" style={{ gap: 8 }}>
                  <AssignPicker
                    bundles={allBundles}
                    onPick={async (bundleId) => {
                      if (await guard(() => bundleApi.assign(task.id, bundleId))) await refresh();
                    }}
                  />
                  <button className="ghost" onClick={() => onStartSession([task.id])}>
                    Work this one
                  </button>
                </div>
              </li>
            ))}
          </ul>
        </div>
      )}
    </section>
  );
}

function BundleCard({
  plan,
  open,
  onToggle,
  onError,
  onChange,
  onStartSession,
}: {
  plan: BundlePlan;
  open: boolean;
  onToggle: () => void;
  onError: ErrorSink;
  onChange: () => Promise<void>;
  onStartSession: (taskIds: number[]) => void;
}) {
  const guard = useGuard(onError);
  const { bundle } = plan;
  const savings = plan.totalContractorCents - plan.totalDiyCents;

  return (
    <div className="card card--flush">
      <button className="bundle__head" onClick={onToggle} aria-expanded={open}>
        <span className="bundle__ident">
          <span className={open ? "bundle__caret is-open" : "bundle__caret"}>▸</span>
          <span className="bundle__title">{bundle.name}</span>
          <code className="slug">{bundle.slug}</code>
        </span>
        <span className="bundle__figures">
          <span>
            <span className="label">ONE TRIP </span>
            <span className="value">{duration(plan.totalMinutes)}</span>
          </span>
          {plan.totalContractorCents > 0 && <span className="save">save {money(savings)}</span>}
          <span className="count">{plan.tasks.length} tasks</span>
        </span>
      </button>

      {open && (
        <>
          {bundle.preconditions && (
            <div className="prep">⚠ Before you start: {bundle.preconditions}</div>
          )}

          <div className="row">
            <dl className="stats">
              {bundle.setupMinutes != null && (
                <div className="stat">
                  <dt>Setup</dt>
                  <dd>{duration(bundle.setupMinutes)}</dd>
                </div>
              )}
              <div className="stat">
                <dt>DIY total</dt>
                <dd>{money(plan.totalDiyCents)}</dd>
              </div>
              {plan.totalContractorCents > 0 && (
                <div className="stat">
                  <dt>Contractor</dt>
                  <dd>{money(plan.totalContractorCents)}</dd>
                </div>
              )}
            </dl>
            <button
              className="row__spacer"
              disabled={plan.tasks.length === 0}
              onClick={() => onStartSession(plan.tasks.map((task) => task.id))}
            >
              Work this bundle
            </button>
            <button
              className="ghost"
              onClick={async () => {
                if (await guard(() => bundleApi.remove(bundle.id))) await onChange();
              }}
            >
              Delete bundle
            </button>
          </div>

          <table className="table">
            <thead>
              <tr>
                <th>Task</th>
                <th>Impact</th>
                <th>Skill</th>
                <th>Time</th>
                <th>DIY</th>
                <th>Contractor</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {plan.tasks.map((task) => (
                <tr key={task.id}>
                  <td>
                    {task.title}
                    {task.permitRequired && <span className="tag tag--warn">permit</span>}
                  </td>
                  <td className={impactClass(task.impact)}>{task.impact ?? "—"}</td>
                  <td className="muted">{skill(task.skillLevel)}</td>
                  <td>{duration(task.minutes)}</td>
                  <td>{money(task.diyCents)}</td>
                  <td className="muted">{money(task.contractorCents)}</td>
                  <td style={{ textAlign: "right" }}>
                    <button
                      className="ghost"
                      title="Remove from this bundle"
                      onClick={async () => {
                        if (await guard(() => bundleApi.unassign(task.id, bundle.id)))
                          await onChange();
                      }}
                    >
                      Remove
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>

          <ShoppingList
            scope={{ bundleId: bundle.id }}
            title="Buy before the trip"
            onError={onError}
            onChange={onChange}
          />
        </>
      )}
    </div>
  );
}

function AssignPicker({
  bundles,
  onPick,
}: {
  bundles: AccessBundle[];
  onPick: (bundleId: number) => Promise<void>;
}) {
  if (bundles.length === 0) return <span className="muted">no bundles yet</span>;

  return (
    <select
      value=""
      onChange={(e) => {
        const id = Number.parseInt(e.currentTarget.value, 10);
        if (Number.isFinite(id)) void onPick(id);
      }}
    >
      <option value="">Add to bundle…</option>
      {bundles.map((bundle) => (
        <option key={bundle.id} value={bundle.id}>
          {bundle.name}
        </option>
      ))}
    </select>
  );
}
