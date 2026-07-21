import { useCallback, useEffect, useState } from "react";

import {
  bundles as bundleApi,
  materials as materialApi,
  projects as projectApi,
  tasks as taskApi,
} from "../api";
import { contractorMid, duration, money } from "../format";
import { useGuard, type ErrorSink } from "../hooks";
import type { BundlePlan, Project, Task } from "../types";

const CLOSED = new Set(["done", "skipped"]);

/** The opening screen: what's outstanding, what DIY is buying you, and the one
 *  trip worth taking next. Every figure is derived from the database — nothing
 *  here is entered twice. */
export function DashboardPanel({
  onError,
  onOpenPlan,
  onStartSession,
}: {
  onError: ErrorSink;
  onOpenPlan: () => void;
  /** Straight from the opening screen to the sheet, no detour through Plan. */
  onStartSession: (taskIds: number[]) => void;
}) {
  const guard = useGuard(onError);
  const [tasks, setTasks] = useState<Task[]>([]);
  const [projects, setProjects] = useState<Project[]>([]);
  const [plans, setPlans] = useState<BundlePlan[]>([]);
  const [toBuyCents, setToBuyCents] = useState(0);
  const [toBuyLines, setToBuyLines] = useState(0);

  const refresh = useCallback(async () => {
    await guard(async () => {
      const [allTasks, allProjects, plan] = await Promise.all([
        taskApi.list(),
        projectApi.list(),
        bundleApi.plan(),
      ]);
      setTasks(allTasks);
      setProjects(allProjects);
      setPlans(plan);

      // The buy figure is per project, so it has to be summed across them.
      const lists = await Promise.all(
        allProjects.map((project) => materialApi.shoppingList({ projectId: project.id })),
      );
      const outstanding = lists.flat().filter((line) => !line.checked);
      setToBuyCents(outstanding.reduce((sum, line) => sum + line.totalCents, 0));
      setToBuyLines(outstanding.length);
    });
  }, [guard]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const open = tasks.filter((task) => !CLOSED.has(task.status));
  const done = tasks.filter((task) => task.status === "done");
  const highImpact = open.filter((task) => (task.impact ?? 0) >= 4);
  const minutes = open.reduce((sum, task) => sum + (task.diyMinutes ?? 0), 0);

  const savings = open.reduce((sum, task) => {
    const quote = contractorMid(task.contractorCostLowCents, task.contractorCostHighCents);
    if (quote == null) return sum;
    return sum + Math.max(0, quote - (task.diyCostCents ?? 0));
  }, 0);

  const bars = projectBars(projects, open);
  const percentDone = tasks.length === 0 ? 0 : Math.round((done.length / tasks.length) * 100);
  const next = plans[0] ?? null;
  // Not everything worth doing is worth a trip. The single highest-impact open
  // task gets its own way in, bundle or no bundle — ties break toward the one
  // that's over quickest.
  const nextTask =
    open
      .slice()
      .sort(
        (a, b) =>
          (b.impact ?? 0) - (a.impact ?? 0) ||
          (a.diyMinutes ?? Number.MAX_SAFE_INTEGER) - (b.diyMinutes ?? Number.MAX_SAFE_INTEGER),
      )[0] ?? null;

  if (tasks.length === 0 && projects.length === 0) {
    return (
      <p className="empty">
        Nothing tracked yet. Start a project, or describe one to the Assistant.
      </p>
    );
  }

  return (
    <div className="view">
      <div className="tiles">
        <div className="tile">
          <div className="tile__label">OPEN TASKS</div>
          <div className="tile__value">{open.length}</div>
          <div className="tile__note tile__note--accent">{highImpact.length} high-impact</div>
        </div>
        <div className="tile">
          <div className="tile__label">HANDS-ON TIME</div>
          <div className="tile__value">{duration(minutes)}</div>
          <div className="tile__note">
            across {projects.length} project{projects.length === 1 ? "" : "s"}
          </div>
        </div>
        <div className="tile">
          <div className="tile__label">DIY SAVINGS</div>
          <div className="tile__value tile__value--accent">{money(savings)}</div>
          <div className="tile__note">vs hiring out</div>
        </div>
        <div className="tile">
          <div className="tile__label">TO BUY</div>
          <div className="tile__value">{money(toBuyCents)}</div>
          <div className="tile__note tile__note--warn">
            {toBuyLines} line{toBuyLines === 1 ? "" : "s"} outstanding
          </div>
        </div>
      </div>

      <div className="dash-split">
        <div className="card">
          <div className="card__head">
            <h2 className="card__title">DIY vs Contractor · by project</h2>
            <span className="muted" style={{ fontSize: 11 }}>
              USD
            </span>
          </div>

          {bars.length === 0 ? (
            <p className="empty">
              No estimates yet. Ask the Assistant for one, or fill them in on a task.
            </p>
          ) : (
            <>
              <div className="chart">
                <div className="chart__rules" />
                {bars.map((bar) => (
                  <div key={bar.name} className="chart__group">
                    <div
                      className="bar bar--diy"
                      style={{ height: `${bar.diyPercent}%` }}
                      title={`${bar.name} · DIY ${money(bar.diy)}`}
                    />
                    <div
                      className="bar bar--pro"
                      style={{ height: `${bar.proPercent}%` }}
                      title={`${bar.name} · contractor ${money(bar.pro)}`}
                    />
                  </div>
                ))}
              </div>
              <div className="chart__labels">
                {bars.map((bar) => (
                  <span key={bar.name} title={bar.name}>
                    {bar.name}
                  </span>
                ))}
              </div>
              <div className="legend">
                <span>
                  <i className="swatch swatch--diy" />
                  DIY cost
                </span>
                <span>
                  <i className="swatch swatch--pro" />
                  Contractor quote
                </span>
              </div>
            </>
          )}
        </div>

        <div className="card">
          <h2 className="card__title">Progress</h2>
          <div style={{ display: "flex", alignItems: "center", gap: 18 }}>
            <div
              className="donut"
              style={{
                background: `conic-gradient(var(--accent) 0 ${percentDone}%, var(--panel-2) ${percentDone}% 100%)`,
              }}
            >
              <div className="donut__hole">
                <div className="donut__value">{percentDone}%</div>
                <div className="donut__label">DONE</div>
              </div>
            </div>
            <div style={{ display: "flex", flexDirection: "column", gap: 9, fontSize: 12 }}>
              <span>
                <i className="swatch swatch--diy" style={{ display: "inline-block", marginRight: 8 }} />
                Done · {done.length}
              </span>
              <span>
                <i className="swatch swatch--pro" style={{ display: "inline-block", marginRight: 8 }} />
                Open · {open.length}
              </span>
              <span className="muted" style={{ maxWidth: 160 }}>
                {plans.length} bundle{plans.length === 1 ? "" : "s"} ready to run.
              </span>
            </div>
          </div>
        </div>
      </div>

      {nextTask && (
        <div className="card row">
          <div>
            <div className="section-label">START ONE THING</div>
            <strong>{nextTask.title}</strong>
            <span className="muted">
              {[
                nextTask.room,
                nextTask.impact != null && `impact ${nextTask.impact}`,
                nextTask.diyMinutes != null && duration(nextTask.diyMinutes),
              ]
                .filter(Boolean)
                .join(" · ")}
            </span>
          </div>
          <button className="row__spacer" onClick={() => onStartSession([nextTask.id])}>
            Work this now
          </button>
        </div>
      )}

      {next && (
        <NextTrip
          plan={next}
          onOpenPlan={onOpenPlan}
          onStartSession={() => onStartSession(next.tasks.map((task) => task.id))}
        />
      )}
    </div>
  );
}

function NextTrip({
  plan,
  onOpenPlan,
  onStartSession,
}: {
  plan: BundlePlan;
  onOpenPlan: () => void;
  onStartSession: () => void;
}) {
  const { bundle } = plan;
  const savings = plan.totalContractorCents - plan.totalDiyCents;

  return (
    <div className="card card--flush trip">
      <div className="trip__head">
        <div style={{ display: "flex", alignItems: "center", gap: 11, flexWrap: "wrap" }}>
          <span className="trip__badge">NEXT TRIP</span>
          <span className="bundle__title">{bundle.name}</span>
          <code className="slug">{bundle.slug}</code>
        </div>
        <span className="muted" style={{ fontSize: 11 }}>
          {bundle.setupMinutes ? `setup ${duration(bundle.setupMinutes)} · ` : ""}paid once per trip
        </span>
      </div>

      {bundle.preconditions && (
        <div className="prep">⚠ Before you start: {bundle.preconditions}</div>
      )}

      <div className="row">
        <dl className="stats">
          <div className="stat">
            <dt>Tasks</dt>
            <dd>{plan.tasks.length}</dd>
          </div>
          <div className="stat">
            <dt>One trip</dt>
            <dd>{duration(plan.totalMinutes)}</dd>
          </div>
          <div className="stat">
            <dt>DIY</dt>
            <dd>{money(plan.totalDiyCents)}</dd>
          </div>
          {plan.totalContractorCents > 0 && (
            <div className="stat">
              <dt>Contractor</dt>
              <dd>
                {money(plan.totalContractorCents)} <span className="good">save {money(savings)}</span>
              </dd>
            </div>
          )}
        </dl>
        <button className="row__spacer" disabled={plan.tasks.length === 0} onClick={onStartSession}>
          Work this trip
        </button>
        <button className="link" onClick={onOpenPlan}>
          Open in Plan →
        </button>
      </div>
    </div>
  );
}

type Bar = { name: string; diy: number; pro: number; diyPercent: number; proPercent: number };

/** The five projects with the most contractor money on the table, as paired
 *  bars scaled to the tallest figure on the chart. */
function projectBars(projects: Project[], open: Task[]): Bar[] {
  const totals = projects.map((project) => {
    const mine = open.filter((task) => task.projectId === project.id);
    return {
      name: project.name,
      diy: mine.reduce((sum, task) => sum + (task.diyCostCents ?? 0), 0),
      pro: mine.reduce(
        (sum, task) =>
          sum + (contractorMid(task.contractorCostLowCents, task.contractorCostHighCents) ?? 0),
        0,
      ),
    };
  });

  const ranked = totals
    .filter((entry) => entry.diy > 0 || entry.pro > 0)
    .sort((a, b) => b.pro - a.pro)
    .slice(0, 5);

  const peak = Math.max(...ranked.map((entry) => Math.max(entry.diy, entry.pro)), 1);

  return ranked.map((entry) => ({
    ...entry,
    diyPercent: (entry.diy / peak) * 100,
    proPercent: (entry.pro / peak) * 100,
  }));
}
