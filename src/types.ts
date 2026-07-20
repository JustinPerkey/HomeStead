/** Mirrors the Rust models in `src-tauri/src/models.rs`.
 *  Dates are ISO strings: `YYYY-MM-DD` for dates, `YYYY-MM-DDTHH:MM:SS` for timestamps. */

export type ProjectStatus = "planned" | "active" | "blocked" | "done" | "abandoned";
export type TaskStatus = "todo" | "in_progress" | "blocked" | "done" | "skipped";
export type IntervalUnit = "day" | "week" | "month" | "year";

export interface Tool {
  id: number;
  name: string;
  brand: string | null;
  modelNumber: string | null;
  serialNumber: string | null;
  category: string | null;
  /** Battery/accessory ecosystem, e.g. "Makita 18V LXT". */
  platform: string | null;
  storageLocation: string | null;
  purchaseDate: string | null;
  purchasePriceCents: number | null;
  quantity: number;
  notes: string | null;
  createdAt: string;
  updatedAt: string;
}

export type NewTool = Partial<Omit<Tool, "id" | "quantity" | "createdAt" | "updatedAt">> & {
  name: string;
};

export type ToolPatch = Partial<Omit<Tool, "id" | "createdAt" | "updatedAt">>;

export interface Project {
  id: number;
  name: string;
  room: string | null;
  description: string | null;
  status: ProjectStatus;
  priority: number;
  season: string | null;
  dueDate: string | null;
  budgetCents: number | null;
  createdAt: string;
  updatedAt: string;
}

export type NewProject = Partial<
  Omit<Project, "id" | "status" | "priority" | "createdAt" | "updatedAt">
> & { name: string };

export interface Task {
  id: number;
  projectId: number | null;
  parentTaskId: number | null;
  title: string;
  notes: string | null;
  room: string | null;
  status: TaskStatus;
  priority: number;
  season: string | null;
  dueDate: string | null;
  estimatedCostCents: number | null;
  actualCostCents: number | null;
  position: number;
  completedAt: string | null;
  createdAt: string;
  updatedAt: string;
}

export type NewTask = Partial<
  Omit<Task, "id" | "status" | "priority" | "position" | "completedAt" | "createdAt" | "updatedAt">
> & { title: string };

export type TaskPatch = Partial<
  Omit<Task, "id" | "parentTaskId" | "completedAt" | "createdAt" | "updatedAt">
>;

export interface TaskFilter {
  projectId?: number;
  room?: string;
  status?: TaskStatus;
  season?: string;
  dueBefore?: string;
  topLevelOnly?: boolean;
}

export interface Recurrence {
  id: number;
  taskId: number;
  intervalUnit: IntervalUnit;
  intervalCount: number;
  anchorToCompletion: boolean;
  lastCompletedOn: string | null;
  nextDueOn: string | null;
  active: boolean;
  createdAt: string;
  updatedAt: string;
}

export interface NewRecurrence {
  taskId: number;
  intervalUnit: IntervalUnit;
  intervalCount: number;
  anchorToCompletion?: boolean;
  nextDueOn?: string;
}
