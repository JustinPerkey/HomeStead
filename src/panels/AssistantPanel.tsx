import { useCallback, useEffect, useState } from "react";

import { artifacts as artifactApi, tasks as taskApi } from "../api";
import { useGuard, type ErrorSink } from "../hooks";
import type { ImportPreview, ImportResult, PromptGoal, Task } from "../types";

const GOALS: { value: PromptGoal; label: string; blurb: string }[] = [
  { value: "estimate", label: "Estimate", blurb: "Fill in time, skill, impact, and pricing." },
  { value: "steps", label: "Steps", blurb: "Write the step-by-step walkthrough." },
  {
    value: "walkthrough",
    label: "Detailed guide",
    blurb: "Expand short steps into the depth you need while doing the work.",
  },
  { value: "materials", label: "Materials", blurb: "Work out what to buy and what it costs." },
  { value: "bundle", label: "Bundle", blurb: "Group tasks that share an access." },
  { value: "brainstorm", label: "Brainstorm", blurb: "Suggest work that isn't on the list yet." },
];

/** Copy out, paste into any chat, paste the reply back. The wrapper handles
 *  the formatting in both directions so the user never sees the grammar. */
export function AssistantPanel({ onError }: { onError: ErrorSink }) {
  const guard = useGuard(onError);
  const [goal, setGoal] = useState<PromptGoal>("estimate");
  const [tasks, setTasks] = useState<Task[]>([]);
  const [selected, setSelected] = useState<Set<number>>(new Set());
  const [context, setContext] = useState("");
  const [prompt, setPrompt] = useState("");
  const [copied, setCopied] = useState(false);

  const [reply, setReply] = useState("");
  const [preview, setPreview] = useState<ImportPreview | null>(null);
  const [result, setResult] = useState<ImportResult | null>(null);

  const refresh = useCallback(async () => {
    await guard(async () => setTasks(await taskApi.list({ topLevelOnly: true })));
  }, [guard]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  function toggle(id: number) {
    setSelected((current) => {
      const next = new Set(current);
      if (!next.delete(id)) next.add(id);
      return next;
    });
  }

  async function build() {
    setCopied(false);
    await guard(async () => {
      const text = await artifactApi.prompt(goal, {
        taskIds: selected.size > 0 ? [...selected] : undefined,
        context: context.trim() || undefined,
      });
      setPrompt(text);
    });
  }

  async function copy() {
    await guard(async () => {
      await navigator.clipboard.writeText(prompt);
      setCopied(true);
    });
  }

  async function check() {
    setResult(null);
    await guard(async () => setPreview(await artifactApi.previewImport(reply)));
  }

  async function apply() {
    await guard(async () => {
      const applied = await artifactApi.applyImport(reply);
      setResult(applied);
      setPreview(null);
      setReply("");
      await refresh();
    });
  }

  const active = GOALS.find((entry) => entry.value === goal);

  return (
    <section className="panel chat">
      <p className="lede">
        Describe a project in plain words. The assistant proposes tasks with impact, skill level,
        time, and a DIY-vs-contractor estimate — you review and add the ones you want.{" "}
        <strong>Nothing leaves this machine without your say-so:</strong> you copy the prompt out
        and paste the reply back.
      </p>

      <div className="card">
        <h3 className="card__title">
          <span className="step-num">1 · </span>Build a prompt
        </h3>

        <div className="chips">
          {GOALS.map((entry) => (
            <button
              key={entry.value}
              className={entry.value === goal ? "chip is-active" : "chip"}
              onClick={() => setGoal(entry.value)}
            >
              {entry.label}
            </button>
          ))}
        </div>
        {active && <p className="muted">{active.blurb}</p>}

        <label className="field">
          Anything the AI should know (your area, your budget, what you own)
          <textarea
            rows={2}
            value={context}
            onChange={(e) => setContext(e.currentTarget.value)}
            placeholder="1950s ranch outside Austin. I own most hand and power tools…"
          />
        </label>

        <details className="picker">
          <summary>
            Tasks: {selected.size === 0 ? "all open tasks" : `${selected.size} selected`}
          </summary>
          <ul className="picker__list">
            {tasks.map((task) => (
              <li key={task.id}>
                <label className="checkbox">
                  <input
                    type="checkbox"
                    checked={selected.has(task.id)}
                    onChange={() => toggle(task.id)}
                  />
                  {task.title}
                </label>
              </li>
            ))}
          </ul>
        </details>

        <div className="card__foot">
          <button onClick={() => void build()}>Build prompt</button>
          {prompt && (
            <button className="ghost" onClick={() => void copy()}>
              {copied ? "Copied" : "Copy to clipboard"}
            </button>
          )}
        </div>

        {prompt && <textarea className="mono" rows={12} readOnly value={prompt} />}
      </div>

      <div className="card">
        <h3 className="card__title">
          <span className="step-num">2 · </span>Paste the reply back
        </h3>
        <p className="muted" style={{ fontSize: 12 }}>
          Paste the whole reply, prose and all — anything that isn't a HomeStead block is ignored.
        </p>
        <textarea
          className="mono"
          rows={10}
          value={reply}
          onChange={(e) => {
            setReply(e.currentTarget.value);
            setPreview(null);
          }}
          placeholder="Paste here…"
        />
        <div className="card__foot">
          <button onClick={() => void check()} disabled={!reply.trim()}>
            Check what changes
          </button>
          {preview && preview.changes.length > 0 && (
            <button onClick={() => void apply()}>Apply {preview.changes.length} change(s)</button>
          )}
        </div>

        {preview && <PreviewList preview={preview} />}
        {result && <ResultSummary result={result} />}
      </div>
    </section>
  );
}

function PreviewList({ preview }: { preview: ImportPreview }) {
  return (
    <>
      {preview.warnings.length > 0 && (
        <div className="callout callout--warn">
          <strong>Skipped:</strong>
          <ul>
            {preview.warnings.map((warning, index) => (
              <li key={index}>{warning}</li>
            ))}
          </ul>
        </div>
      )}

      {preview.changes.length === 0 ? (
        <p className="empty">Nothing to import from that.</p>
      ) : (
        <ul className="list">
          {preview.changes.map((change, index) => (
            <li key={index} className="list__row">
              <div>
                <span className={change.action.startsWith("create") ? "tag tag--new" : "tag"}>
                  {change.action.startsWith("create") ? "new" : "update"}
                </span>
                <strong>{change.title}</strong>
                <span className="muted">{change.details.join(" · ")}</span>
              </div>
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

function ResultSummary({ result }: { result: ImportResult }) {
  const parts = [
    result.tasksCreated && `${result.tasksCreated} task(s) created`,
    result.tasksUpdated && `${result.tasksUpdated} updated`,
    result.bundlesCreated && `${result.bundlesCreated} bundle(s) created`,
    result.materialsWritten && `${result.materialsWritten} materials`,
    result.stepsWritten && `${result.stepsWritten} steps`,
  ].filter(Boolean);

  return <p className="callout">Imported: {parts.join(", ") || "nothing changed"}.</p>;
}
