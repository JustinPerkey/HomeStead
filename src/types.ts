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
  /** 1 hand tools .. 5 licensed trade. */
  skillLevel: Scale | null;
  /** 1 cosmetic .. 5 prevents damage or failure. */
  impact: Scale | null;
  diyMinutes: number | null;
  diyCostCents: number | null;
  contractorCostLowCents: number | null;
  contractorCostHighCents: number | null;
  permitRequired: boolean;
}

/** The 1-5 scales used for skill and impact. */
export type Scale = 1 | 2 | 3 | 4 | 5;

export type NewTask = Partial<
  Omit<
    Task,
    | "id"
    | "status"
    | "priority"
    | "position"
    | "completedAt"
    | "createdAt"
    | "updatedAt"
    | "permitRequired"
  >
> & { title: string; permitRequired?: boolean };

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

/** A state the house has to be in before any of its tasks can start: ceiling
 *  open, water main off, ladder on the roof. Tasks join many bundles. */
export interface AccessBundle {
  id: number;
  /** Stable identifier used in artifacts and AI round-trips. */
  slug: string;
  name: string;
  description: string | null;
  room: string | null;
  preconditions: string | null;
  /** Minutes to open and re-close the access, paid once per trip. */
  setupMinutes: number | null;
  createdAt: string;
  updatedAt: string;
}

export type NewAccessBundle = Partial<Omit<AccessBundle, "id" | "createdAt" | "updatedAt">> & {
  name: string;
};

export type AccessBundlePatch = Partial<
  Omit<AccessBundle, "id" | "slug" | "createdAt" | "updatedAt">
>;

/** A bundle with its open tasks ranked, plus what the whole trip costs. */
export interface BundlePlan {
  bundle: AccessBundle;
  tasks: PlannedTask[];
  totalMinutes: number;
  totalDiyCents: number;
  totalContractorCents: number;
}

export type PlannedTask = Task & {
  minutes: number | null;
  diyCents: number;
  contractorCents: number | null;
  materialsCents: number;
  /** Higher is more worth doing: impact weighed against time and cost. */
  score: number;
};

/** A planned bill-of-materials line. `parts` is the procurement log; this is
 *  what the estimates are built from. */
export interface Material {
  id: number;
  taskId: number | null;
  projectId: number | null;
  name: string;
  spec: string | null;
  quantity: number;
  unit: string;
  unitCostCents: number | null;
  vendor: string | null;
  sku: string | null;
  url: string | null;
  onHand: boolean;
  notes: string | null;
  position: number;
  createdAt: string;
  updatedAt: string;
}

export type NewMaterial = Partial<Omit<Material, "id" | "createdAt" | "updatedAt">> & {
  name: string;
};

export type MaterialPatch = Partial<
  Omit<Material, "id" | "taskId" | "projectId" | "createdAt" | "updatedAt">
>;

/** What to build a shopping list from. Exactly one field must be set. */
export interface ShoppingScope {
  projectId?: number;
  bundleId?: number;
  taskId?: number;
}

export interface ShoppingLine {
  name: string;
  unit: string;
  quantity: number;
  unitCostCents: number | null;
  /** What's still to spend: a checked line counts as zero. */
  totalCents: number;
  vendor: string | null;
  /** Nothing left to buy: on hand, or already in the tool library. */
  checked: boolean;
  /** The tool library already has this by name. */
  owned: boolean;
  /** The material rows this line came from — what a check writes back to. */
  materialIds: number[];
  /** Preformatted, so the UI doesn't reimplement currency rules. */
  total: string;
}

export interface ShoppingCheckResult {
  /** Where the item landed in the tool library, when checking put it there. */
  tool: Tool | null;
  /** False when a tool of that name already existed and was left alone. */
  toolCreated: boolean;
  /** Unchecking pulled the auto-filed tool row back out. */
  toolRemoved: boolean;
}

export interface Step {
  id: number;
  taskId: number;
  position: number;
  instruction: string;
  minutes: number | null;
  skillLevel: Scale | null;
  /** Safety callout surfaced before the step in exported artifacts. */
  warning: string | null;
  createdAt: string;
  updatedAt: string;
}

export type NewStep = Partial<Omit<Step, "id" | "createdAt" | "updatedAt">> & {
  taskId: number;
  instruction: string;
};

export type StepPatch = Partial<Omit<Step, "id" | "taskId" | "createdAt" | "updatedAt">>;

/** One sitting's worth of work, assembled from hand-picked tasks. Nothing is
 *  stored: closing the window loses only the tick marks. */
export interface WorkSession {
  tasks: SessionTask[];
  /** Every linked tool, deduped across the tasks that need it. */
  tools: SessionTool[];
  materials: ShoppingLine[];
  preconditions: Precondition[];
  /** Titles of tasks that need a permit. */
  permits: string[];
  /** Includes each bundle's setup, counted once. */
  totalMinutes: number;
  totalSteps: number;
}

export type SessionTask = Task & {
  steps: Step[];
  minutes: number | null;
  project: string | null;
  toolIds: number[];
};

export type SessionTool = Tool & {
  /** Which of the session's tasks asked for it. */
  taskIds: number[];
};

export interface Precondition {
  bundle: string;
  text: string | null;
  setupMinutes: number | null;
}

/** What to ask an AI for. The reply format is the same either way. */
export type PromptGoal =
  | "estimate"
  | "steps"
  | "walkthrough"
  | "materials"
  | "bundle"
  | "brainstorm";

export interface ExportResult {
  directory: string;
  masterPath: string;
  projectPaths: string[];
}

export interface ImportChange {
  action: "createTask" | "updateTask" | "createBundle" | "updateBundle";
  title: string;
  /** Human-readable summary, e.g. ["time 3h", "2 materials"]. */
  details: string[];
}

export interface ImportPreview {
  changes: ImportChange[];
  /** Blocks that could not be read, and why. */
  warnings: string[];
}

export interface ImportResult {
  tasksCreated: number;
  tasksUpdated: number;
  bundlesCreated: number;
  materialsWritten: number;
  stepsWritten: number;
  warnings: string[];
}
