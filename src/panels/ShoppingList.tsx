import { useCallback, useEffect, useState } from "react";

import { materials as materialApi } from "../api";
import { money } from "../format";
import { useGuard, type ErrorSink } from "../hooks";
import type { ShoppingCheckResult, ShoppingLine, ShoppingScope } from "../types";

/** The buy list for a project, a whole group, or one task — the same merged
 *  lines everywhere. Ticking a line marks its materials on hand and files the
 *  item in the tool library, so the next project knows you already have it. */
export function ShoppingList({
  scope,
  title = "Shopping list",
  reloadToken,
  onError,
  onChange,
}: {
  scope: ShoppingScope;
  title?: string;
  /** Change this to pull the list again after materials moved elsewhere. */
  reloadToken?: number;
  onError: ErrorSink;
  /** Called after a check, since costs elsewhere move with it. */
  onChange?: () => Promise<void>;
}) {
  const guard = useGuard(onError);
  const [lines, setLines] = useState<ShoppingLine[]>([]);
  const [notice, setNotice] = useState<string | null>(null);

  // Spread the scope so a caller passing an object literal doesn't re-fetch
  // on every render.
  const { projectId, bundleId, taskId } = scope;
  const refresh = useCallback(async () => {
    await guard(async () =>
      setLines(await materialApi.shoppingList({ projectId, bundleId, taskId })),
    );
  }, [guard, projectId, bundleId, taskId, reloadToken]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  async function toggle(line: ShoppingLine, checked: boolean) {
    // `guard` only reports success, so the result rides back in a holder.
    const held: { result?: ShoppingCheckResult } = {};
    await guard(async () => {
      held.result = await materialApi.check(line.materialIds, checked);
    });
    if (!held.result) return;
    setNotice(
      !checked
        ? held.result.toolRemoved
          ? `${line.name} is back on the list, and out of Tools`
          : `${line.name} is back on the list`
        : held.result.toolCreated
          ? `${line.name} added to Tools`
          : `${line.name} was already in Tools`,
    );
    await refresh();
    await onChange?.();
  }

  if (lines.length === 0) return null;

  const left = lines.reduce((sum, line) => sum + line.totalCents, 0);
  const covered = lines.filter((line) => line.checked).length;

  return (
    <details className="card" open>
      <summary className="card__title">
        {title} — {money(left)} to buy
        {covered > 0 && (
          <span className="muted">
            {" "}
            · {covered} of {lines.length} covered
          </span>
        )}
      </summary>

      {notice && <p className="muted">{notice}</p>}

      <table className="table">
        <thead>
          <tr>
            <th>Got</th>
            <th>Material</th>
            <th>Qty</th>
            <th>Total</th>
            <th>Vendor</th>
          </tr>
        </thead>
        <tbody>
          {lines.map((line) => (
            <tr key={line.materialIds.join("-")} className={line.checked ? "is-muted" : undefined}>
              <td>
                <input
                  type="checkbox"
                  checked={line.checked}
                  aria-label={`Got ${line.name}`}
                  title={line.owned ? "Already in your tools — untick to buy it again" : undefined}
                  onChange={(e) => void toggle(line, e.currentTarget.checked)}
                />
              </td>
              <td>
                {line.name}
                {line.owned && <span className="tag">in tools</span>}
              </td>
              <td>
                {line.quantity} {line.unit}
              </td>
              <td>{line.total}</td>
              <td>{line.vendor ?? "—"}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </details>
  );
}
