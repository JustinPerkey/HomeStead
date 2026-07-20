/** Display helpers. These mirror the Rust formatters in `src-tauri/src/artifact.rs`
 *  so the app and the exported markdown read the same way. */

import type { TaskStatus } from "./types";

const currency = new Intl.NumberFormat(undefined, {
  style: "currency",
  currency: "USD",
});

export function money(cents: number | null | undefined): string {
  return cents == null ? "—" : currency.format(cents / 100);
}

/** `45m`, `2h 30m`, `3h`. */
export function duration(minutes: number | null | undefined): string {
  if (minutes == null) return "—";
  const hours = Math.floor(minutes / 60);
  const rest = minutes % 60;
  if (hours === 0) return `${rest}m`;
  return rest === 0 ? `${hours}h` : `${hours}h ${rest}m`;
}

export const SKILL_LABELS: Record<number, string> = {
  1: "hand tools",
  2: "basic DIY",
  3: "confident DIY",
  4: "advanced",
  5: "licensed trade",
};

export const IMPACT_LABELS: Record<number, string> = {
  1: "cosmetic",
  2: "nice to have",
  3: "quality of life",
  4: "fixes a problem",
  5: "prevents damage",
};

export function skill(level: number | null | undefined): string {
  return level == null ? "—" : `${level} · ${SKILL_LABELS[level] ?? ""}`.trim();
}

/** `$450.00–$700.00`, collapsing to one figure when the ends match. */
export function costRange(low: number | null, high: number | null): string {
  if (low == null && high == null) return "—";
  if (low == null || high == null) return money(low ?? high);
  return low === high ? money(low) : `${money(low)}–${money(high)}`;
}

/** Dollars typed into an input, as cents. Empty or unparseable reads as "not
 *  set" rather than zero — a blank field means unknown, not free. */
export function centsFromInput(value: string): number | null {
  const cleaned = value.replace(/[^0-9.]/g, "");
  if (cleaned === "") return null;
  const dollars = Number.parseFloat(cleaned);
  return Number.isFinite(dollars) ? Math.round(dollars * 100) : null;
}

/** The inverse, for putting a stored value back in an input. */
export function inputFromCents(cents: number | null | undefined): string {
  return cents == null ? "" : (cents / 100).toFixed(2);
}

export function numberFromInput(value: string): number | null {
  const parsed = Number.parseInt(value, 10);
  return Number.isFinite(parsed) ? parsed : null;
}

/** Impact reads as a ramp rather than a number: 4-5 stand out, 1-2 recede. */
export function impactClass(impact: number | null | undefined): string {
  if (impact == null) return "impact--low";
  return impact >= 4 ? "impact--high" : impact === 3 ? "impact--mid" : "impact--low";
}

const STATUS_PILLS: Record<TaskStatus, string> = {
  todo: "pill pill--muted",
  in_progress: "pill pill--accent",
  blocked: "pill pill--danger",
  done: "pill pill--good",
  skipped: "pill pill--muted",
};

const STATUS_LABELS: Record<TaskStatus, string> = {
  todo: "Todo",
  in_progress: "In progress",
  blocked: "Blocked",
  done: "Done",
  skipped: "Skipped",
};

export function statusPillClass(status: TaskStatus): string {
  return STATUS_PILLS[status];
}

export function statusLabel(status: TaskStatus): string {
  return STATUS_LABELS[status];
}

/** The midpoint of a contractor quote, for comparing against a DIY cost. */
export function contractorMid(low: number | null, high: number | null): number | null {
  if (low == null && high == null) return null;
  if (low == null || high == null) return low ?? high;
  return Math.round((low + high) / 2);
}
