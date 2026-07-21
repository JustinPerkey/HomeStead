import { useState } from "react";

import { artifacts as artifactApi } from "../api";
import { useGuard, type ErrorSink } from "../hooks";
import type { ImportPreview } from "../types";

/** The whole copy-out/paste-back round trip for one task's walkthrough, in the
 *  place you notice it's too thin — mid-job on the session sheet, or while
 *  writing the task up.
 *
 *  Planning steps are short by design: "replace the fan" is one line on a list.
 *  Standing under the fan you want the duct size, the screw pattern, and what
 *  wrong looks like. This asks for that, and the reply replaces the short steps
 *  wholesale rather than piling more lines on top of them. */
export function StepGuide({
  taskId,
  taskTitle,
  hasSteps,
  onError,
  onApplied,
}: {
  taskId: number;
  taskTitle: string;
  /** Changes the pitch: expand what's there, or write it from nothing. */
  hasSteps: boolean;
  onError: ErrorSink;
  /** The steps were rewritten — whoever is showing them has to pull again. */
  onApplied: () => Promise<void>;
}) {
  const guard = useGuard(onError);
  const [prompt, setPrompt] = useState("");
  const [copied, setCopied] = useState(false);
  const [context, setContext] = useState("");
  const [reply, setReply] = useState("");
  const [preview, setPreview] = useState<ImportPreview | null>(null);
  const [written, setWritten] = useState<number | null>(null);

  async function build() {
    setCopied(false);
    setWritten(null);
    await guard(async () => {
      const text = await artifactApi.prompt("walkthrough", {
        taskIds: [taskId],
        context: context.trim() || undefined,
      });
      setPrompt(text);
      // Copying is the only reason to build one, so don't make it two clicks.
      await navigator.clipboard.writeText(text);
      setCopied(true);
    });
  }

  async function apply() {
    await guard(async () => {
      const result = await artifactApi.applyImport(reply);
      setWritten(result.stepsWritten);
      setPreview(null);
      setReply("");
      setPrompt("");
      await onApplied();
    });
  }

  return (
    <details className="guide">
      <summary>{hasSteps ? "These steps too short? Get the long version" : "Get a walkthrough"}</summary>

      <p className="muted" style={{ fontSize: 12 }}>
        Builds a prompt about <strong>{taskTitle}</strong> and copies it. Paste it into any chat,
        paste the reply back below, and the detailed steps replace the short ones.
      </p>

      <label className="field">
        Anything the AI should know about this job
        <textarea
          rows={2}
          value={context}
          onChange={(e) => setContext(e.currentTarget.value)}
          placeholder="Ceiling is plaster over lath. I've never wired a fan before…"
        />
      </label>

      <div className="card__foot">
        <button onClick={() => void build()}>{prompt ? "Rebuild prompt" : "Build the prompt"}</button>
        {prompt && (
          <button
            className="ghost"
            onClick={() =>
              void guard(async () => {
                await navigator.clipboard.writeText(prompt);
                setCopied(true);
              })
            }
          >
            {copied ? "Copied" : "Copy again"}
          </button>
        )}
      </div>

      {prompt && <textarea className="mono" rows={8} readOnly value={prompt} />}

      <textarea
        className="mono"
        rows={6}
        value={reply}
        onChange={(e) => {
          setReply(e.currentTarget.value);
          setPreview(null);
        }}
        placeholder="Paste the reply here…"
      />

      <div className="card__foot">
        <button onClick={() => void guard(async () => setPreview(await artifactApi.previewImport(reply)))} disabled={!reply.trim()}>
          Check what changes
        </button>
        {preview && preview.changes.length > 0 && (
          <button onClick={() => void apply()}>Replace the steps</button>
        )}
      </div>

      {preview && (
        <p className={preview.changes.length === 0 ? "empty" : "callout"}>
          {preview.changes.length === 0
            ? "Nothing in that reply to import."
            : preview.changes.map((change) => `${change.title}: ${change.details.join(", ")}`).join(" · ")}
        </p>
      )}

      {preview?.warnings.map((warning, index) => (
        <p key={index} className="callout callout--warn">
          {warning}
        </p>
      ))}

      {written != null && (
        <p className="callout">
          {written > 0 ? `${written} steps written.` : "Applied, but the reply had no steps in it."}
        </p>
      )}
    </details>
  );
}
