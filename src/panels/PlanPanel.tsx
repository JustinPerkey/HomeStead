import { useCallback, useEffect, useState } from "react";

import { bundles as bundleApi } from "../api";
import { duration, money, skill } from "../format";
import { useGuard, type ErrorSink } from "../hooks";
import type { AccessBundle, BundlePlan, Task } from "../types";
import { ShoppingList } from "./ShoppingList";

/** The reason the app exists: everything you can knock out in one trip, once
 *  the ceiling is open or the water is off. */
export function PlanPanel({ onError }: { onError: ErrorSink }) {
  const guard = useGuard(onError);
  const [plans, setPlans] = useState<BundlePlan[]>([]);
  const [loose, setLoose] = useState<Task[]>([]);
  // `plan()` only returns bundles that have open work, so an empty one would
  // be invisible and unassignable. The full list drives the picker.
  const [allBundles, setAllBundles] = useState<AccessBundle[]>([]);
  const [name, setName] = useState("");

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

  const planned = new Set(plans.map((plan) => plan.bundle.id));
  const empty = allBundles.filter((bundle) => !planned.has(bundle.id));

  return (
    <section className="panel">
      <div className="panel__bar">
        <p className="panel__lede">
          Each group shares an access you only open once. Do the whole group in one trip.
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
          <BundleCard key={plan.bundle.id} plan={plan} onError={onError} onChange={refresh} />
        ))
      )}

      {empty.length > 0 && (
        <p className="muted">
          Waiting for work: {empty.map((bundle) => bundle.name).join(", ")}
        </p>
      )}

      {loose.length > 0 && (
        <div className="card">
          <h3 className="card__title">Not grouped yet</h3>
          <p className="muted">
            These have nothing to be batched with. Put them in a bundle so they surface next time
            that part of the house is open.
          </p>
          <ul className="list">
            {loose.map((task) => (
              <li key={task.id} className="list__row">
                <div>
                  <strong>{task.title}</strong>
                  <span className="muted">
                    {[task.room, task.impact && `impact ${task.impact}`]
                      .filter(Boolean)
                      .join(" · ")}
                  </span>
                </div>
                <AssignPicker
                  bundles={allBundles}
                  onPick={async (bundleId) => {
                    if (await guard(() => bundleApi.assign(task.id, bundleId))) await refresh();
                  }}
                />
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
  onError,
  onChange,
}: {
  plan: BundlePlan;
  onError: ErrorSink;
  onChange: () => Promise<void>;
}) {
  const guard = useGuard(onError);
  const { bundle } = plan;
  const savings = plan.totalContractorCents - plan.totalDiyCents;

  return (
    <div className="card">
      <div className="card__head">
        <div>
          <h3 className="card__title">{bundle.name}</h3>
          <code className="slug">{bundle.slug}</code>
        </div>
        <button
          className="ghost"
          onClick={async () => {
            if (await guard(() => bundleApi.remove(bundle.id))) await onChange();
          }}
        >
          Delete bundle
        </button>
      </div>

      {bundle.preconditions && (
        <p className="callout">
          <strong>Before you start:</strong> {bundle.preconditions}
        </p>
      )}

      <dl className="stats">
        <Stat label="Tasks" value={String(plan.tasks.length)} />
        <Stat
          label="One trip"
          value={duration(plan.totalMinutes)}
          note={bundle.setupMinutes ? `includes ${duration(bundle.setupMinutes)} setup` : undefined}
        />
        <Stat label="DIY" value={money(plan.totalDiyCents)} />
        {plan.totalContractorCents > 0 && (
          <Stat label="Contractor" value={money(plan.totalContractorCents)} note={`save ${money(savings)}`} />
        )}
      </dl>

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
              <td>{task.impact ?? "—"}</td>
              <td>{skill(task.skillLevel)}</td>
              <td>{duration(task.minutes)}</td>
              <td>{money(task.diyCents)}</td>
              <td>{money(task.contractorCents)}</td>
              <td>
                <button
                  className="ghost"
                  title="Remove from this bundle"
                  onClick={async () => {
                    if (await guard(() => bundleApi.unassign(task.id, bundle.id))) await onChange();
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

function Stat({ label, value, note }: { label: string; value: string; note?: string }) {
  return (
    <div className="stat">
      <dt>{label}</dt>
      <dd>
        {value}
        {note && <span className="muted"> {note}</span>}
      </dd>
    </div>
  );
}
