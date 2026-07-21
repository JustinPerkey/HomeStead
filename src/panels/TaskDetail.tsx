import { useCallback, useEffect, useState } from "react";

import {
  materials as materialApi,
  session as sessionApi,
  steps as stepApi,
  tasks as taskApi,
  tools as toolApi,
} from "../api";
import {
  centsFromInput,
  IMPACT_LABELS,
  inputFromCents,
  money,
  numberFromInput,
  SKILL_LABELS,
} from "../format";
import { useGuard, type ErrorSink } from "../hooks";
import type { Material, Scale, Step, Task, Tool } from "../types";
import { ShoppingList } from "./ShoppingList";
import { StepGuide } from "./StepGuide";

/** Everything that makes up a task's own artifact: the estimate, the bill of
 *  materials, and the walkthrough. */
export function TaskDetail({
  task,
  onError,
  onChange,
}: {
  task: Task;
  onError: ErrorSink;
  onChange: () => Promise<void>;
}) {
  // The checklist below is built from the same rows the editor writes, so it
  // has to pull again whenever a material is added or removed.
  const [version, setVersion] = useState(0);

  async function materialsChanged() {
    setVersion((n) => n + 1);
    await onChange();
  }

  return (
    <div className="task-detail">
      <EstimateForm task={task} onError={onError} onChange={onChange} />
      <MaterialsEditor task={task} onError={onError} onChange={materialsChanged} />
      <ShoppingList
        scope={{ taskId: task.id }}
        title="Shopping list for this task"
        reloadToken={version}
        onError={onError}
        onChange={onChange}
      />
      <ToolsEditor task={task} onError={onError} />
      <StepsEditor task={task} onError={onError} />
    </div>
  );
}

/** What to carry in for this task, out of the tools you already own. This is
 *  the only thing that fills a work session's gather list. */
function ToolsEditor({ task, onError }: { task: Task; onError: ErrorSink }) {
  const guard = useGuard(onError);
  const [linked, setLinked] = useState<Tool[]>([]);
  const [library, setLibrary] = useState<Tool[]>([]);

  const refresh = useCallback(async () => {
    await guard(async () => {
      const [mine, all] = await Promise.all([sessionApi.toolsFor(task.id), toolApi.list()]);
      setLinked(mine);
      setLibrary(all);
    });
  }, [guard, task.id]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const held = new Set(linked.map((tool) => tool.id));
  const available = library.filter((tool) => !held.has(tool.id));

  return (
    <div className="card">
      <h4 className="card__title">Tools</h4>
      {linked.length === 0 ? (
        <p className="muted">
          Nothing listed. Link what this job needs and a work session will tell you to bring it.
        </p>
      ) : (
        <ul className="list">
          {linked.map((tool) => (
            <li key={tool.id} className="list__row">
              <div>
                <strong>{tool.name}</strong>
                <span className="muted">
                  {[tool.brand, tool.platform, tool.storageLocation].filter(Boolean).join(" · ") ||
                    "no storage location recorded"}
                </span>
              </div>
              <button
                className="ghost"
                onClick={async () => {
                  if (await guard(() => sessionApi.unlinkTool(task.id, tool.id))) await refresh();
                }}
              >
                Remove
              </button>
            </li>
          ))}
        </ul>
      )}

      {available.length === 0 ? (
        <p className="muted" style={{ fontSize: 12 }}>
          {library.length === 0
            ? "Your tool library is empty — add tools on the Tools tab first."
            : "Everything you own is already on this task."}
        </p>
      ) : (
        <select
          value=""
          onChange={async (e) => {
            const id = Number.parseInt(e.currentTarget.value, 10);
            if (!Number.isFinite(id)) return;
            if (await guard(() => sessionApi.linkTool(task.id, id))) await refresh();
          }}
        >
          <option value="">Add a tool…</option>
          {available.map((tool) => (
            <option key={tool.id} value={tool.id}>
              {tool.name}
            </option>
          ))}
        </select>
      )}
    </div>
  );
}

function EstimateForm({
  task,
  onError,
  onChange,
}: {
  task: Task;
  onError: ErrorSink;
  onChange: () => Promise<void>;
}) {
  const guard = useGuard(onError);
  const [skillLevel, setSkillLevel] = useState<string>(task.skillLevel?.toString() ?? "");
  const [impact, setImpact] = useState<string>(task.impact?.toString() ?? "");
  const [minutes, setMinutes] = useState<string>(task.diyMinutes?.toString() ?? "");
  const [diy, setDiy] = useState(inputFromCents(task.diyCostCents));
  const [low, setLow] = useState(inputFromCents(task.contractorCostLowCents));
  const [high, setHigh] = useState(inputFromCents(task.contractorCostHighCents));
  const [permit, setPermit] = useState(task.permitRequired);
  const [saved, setSaved] = useState(false);

  async function save(event: React.FormEvent) {
    event.preventDefault();
    setSaved(false);
    const ok = await guard(() =>
      taskApi.update(task.id, {
        skillLevel: (numberFromInput(skillLevel) as Scale | null) ?? undefined,
        impact: (numberFromInput(impact) as Scale | null) ?? undefined,
        diyMinutes: numberFromInput(minutes) ?? undefined,
        diyCostCents: centsFromInput(diy) ?? undefined,
        contractorCostLowCents: centsFromInput(low) ?? undefined,
        contractorCostHighCents: centsFromInput(high) ?? undefined,
        permitRequired: permit,
      }),
    );
    if (ok) {
      setSaved(true);
      await onChange();
    }
  }

  return (
    <form className="card" onSubmit={save}>
      <h4 className="card__title">Estimate</h4>
      <div className="grid">
        <label>
          Skill
          <select value={skillLevel} onChange={(e) => setSkillLevel(e.currentTarget.value)}>
            <option value="">—</option>
            {Object.entries(SKILL_LABELS).map(([level, label]) => (
              <option key={level} value={level}>
                {level} · {label}
              </option>
            ))}
          </select>
        </label>
        <label>
          Impact
          <select value={impact} onChange={(e) => setImpact(e.currentTarget.value)}>
            <option value="">—</option>
            {Object.entries(IMPACT_LABELS).map(([level, label]) => (
              <option key={level} value={level}>
                {level} · {label}
              </option>
            ))}
          </select>
        </label>
        <label>
          DIY minutes
          <input
            inputMode="numeric"
            value={minutes}
            onChange={(e) => setMinutes(e.currentTarget.value)}
            placeholder="180"
          />
        </label>
        <label>
          DIY cost
          <input value={diy} onChange={(e) => setDiy(e.currentTarget.value)} placeholder="145.00" />
        </label>
        <label>
          Contractor low
          <input value={low} onChange={(e) => setLow(e.currentTarget.value)} placeholder="450.00" />
        </label>
        <label>
          Contractor high
          <input value={high} onChange={(e) => setHigh(e.currentTarget.value)} placeholder="700.00" />
        </label>
      </div>
      <div className="card__foot">
        <label className="checkbox">
          <input type="checkbox" checked={permit} onChange={(e) => setPermit(e.currentTarget.checked)} />
          Permit required
        </label>
        <button type="submit">Save estimate</button>
        {saved && <span className="muted">saved</span>}
      </div>
    </form>
  );
}

function MaterialsEditor({
  task,
  onError,
  onChange,
}: {
  task: Task;
  onError: ErrorSink;
  onChange: () => Promise<void>;
}) {
  const guard = useGuard(onError);
  const [rows, setRows] = useState<Material[]>([]);
  const [name, setName] = useState("");
  const [quantity, setQuantity] = useState("1");
  const [unit, setUnit] = useState("each");
  const [cost, setCost] = useState("");

  const refresh = useCallback(async () => {
    await guard(async () => setRows(await materialApi.list({ taskId: task.id })));
  }, [guard, task.id]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  async function add(event: React.FormEvent) {
    event.preventDefault();
    if (!name.trim()) return;
    const ok = await guard(() =>
      materialApi.create({
        taskId: task.id,
        name: name.trim(),
        quantity: Number.parseFloat(quantity) || 1,
        unit: unit.trim() || "each",
        unitCostCents: centsFromInput(cost) ?? undefined,
      }),
    );
    if (ok) {
      setName("");
      setQuantity("1");
      setCost("");
      await refresh();
      // The project shopping list and cost roll-up both move when a material
      // is added, so the parent has to reload too.
      await onChange();
    }
  }

  return (
    <div className="card">
      <h4 className="card__title">Materials</h4>
      {rows.length === 0 ? (
        <p className="muted">Nothing listed. Add what you have to buy.</p>
      ) : (
        <ul className="list">
          {rows.map((row) => (
            <li key={row.id} className="list__row">
              <div>
                <strong>{row.name}</strong>
                <span className="muted">
                  {row.quantity} {row.unit}
                  {row.unitCostCents != null && ` · ${money(row.unitCostCents)} each`}
                  {row.onHand && " · on hand"}
                </span>
              </div>
              <button
                className="ghost"
                onClick={async () => {
                  if (await guard(() => materialApi.remove(row.id))) {
                    await refresh();
                    await onChange();
                  }
                }}
              >
                Remove
              </button>
            </li>
          ))}
        </ul>
      )}

      <form className="inline-form inline-form--wide" onSubmit={add}>
        <input
          value={name}
          onChange={(e) => setName(e.currentTarget.value)}
          placeholder="Material…"
        />
        <input
          className="narrow"
          value={quantity}
          onChange={(e) => setQuantity(e.currentTarget.value)}
          aria-label="Quantity"
        />
        <input
          className="narrow"
          value={unit}
          onChange={(e) => setUnit(e.currentTarget.value)}
          aria-label="Unit"
        />
        <input
          className="narrow"
          value={cost}
          onChange={(e) => setCost(e.currentTarget.value)}
          placeholder="$ each"
          aria-label="Unit cost"
        />
        <button type="submit">Add</button>
      </form>
    </div>
  );
}

function StepsEditor({ task, onError }: { task: Task; onError: ErrorSink }) {
  const guard = useGuard(onError);
  const [rows, setRows] = useState<Step[]>([]);
  const [instruction, setInstruction] = useState("");
  const [minutes, setMinutes] = useState("");

  const refresh = useCallback(async () => {
    await guard(async () => setRows(await stepApi.list(task.id)));
  }, [guard, task.id]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  async function add(event: React.FormEvent) {
    event.preventDefault();
    if (!instruction.trim()) return;
    const ok = await guard(() =>
      stepApi.create({
        taskId: task.id,
        instruction: instruction.trim(),
        minutes: numberFromInput(minutes) ?? undefined,
      }),
    );
    if (ok) {
      setInstruction("");
      setMinutes("");
      await refresh();
    }
  }

  /** Swap a step with its neighbour and send the whole new order. */
  async function move(index: number, delta: number) {
    const target = index + delta;
    if (target < 0 || target >= rows.length) return;
    const ids = rows.map((row) => row.id);
    [ids[index], ids[target]] = [ids[target], ids[index]];
    if (await guard(() => stepApi.reorder(task.id, ids))) await refresh();
  }

  return (
    <div className="card">
      <h4 className="card__title">Steps</h4>
      {rows.length === 0 ? (
        <p className="muted">No walkthrough yet. Write it here, or ask for one below.</p>
      ) : (
        <ol className="steps">
          {rows.map((row, index) => (
            <li key={row.id}>
              <div className="steps__body">
                <span>{row.instruction}</span>
                {(row.minutes != null || row.skillLevel != null) && (
                  <span className="muted">
                    {[row.minutes != null && `${row.minutes}m`, row.skillLevel != null && `skill ${row.skillLevel}`]
                      .filter(Boolean)
                      .join(" · ")}
                  </span>
                )}
                {row.warning && <p className="callout callout--warn">⚠ {row.warning}</p>}
              </div>
              <div className="steps__controls">
                <button className="ghost" onClick={() => void move(index, -1)} disabled={index === 0}>
                  ↑
                </button>
                <button
                  className="ghost"
                  onClick={() => void move(index, 1)}
                  disabled={index === rows.length - 1}
                >
                  ↓
                </button>
                <button
                  className="ghost"
                  onClick={async () => {
                    if (await guard(() => stepApi.remove(row.id))) await refresh();
                  }}
                >
                  Remove
                </button>
              </div>
            </li>
          ))}
        </ol>
      )}

      <form className="inline-form inline-form--wide" onSubmit={add}>
        <input
          value={instruction}
          onChange={(e) => setInstruction(e.currentTarget.value)}
          placeholder="Next step…"
        />
        <input
          className="narrow"
          inputMode="numeric"
          value={minutes}
          onChange={(e) => setMinutes(e.currentTarget.value)}
          placeholder="min"
          aria-label="Minutes"
        />
        <button type="submit">Add</button>
      </form>

      <StepGuide
        taskId={task.id}
        taskTitle={task.title}
        hasSteps={rows.length > 0}
        onError={onError}
        onApplied={refresh}
      />
    </div>
  );
}
