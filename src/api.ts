import { invoke } from "@tauri-apps/api/core";

import type {
  AccessBundle,
  AccessBundlePatch,
  BundlePlan,
  ExportResult,
  ImportPreview,
  ImportResult,
  Material,
  MaterialPatch,
  NewAccessBundle,
  NewMaterial,
  NewProject,
  NewRecurrence,
  NewStep,
  NewTask,
  NewTool,
  Project,
  ProjectStatus,
  PromptGoal,
  Recurrence,
  ShoppingCheckResult,
  ShoppingLine,
  ShoppingScope,
  Step,
  StepPatch,
  Task,
  TaskFilter,
  TaskPatch,
  Tool,
  ToolPatch,
  WorkSession,
} from "./types";

/** Typed wrappers around the Rust commands registered in `src-tauri/src/lib.rs`.
 *  Command errors arrive as strings; callers should catch and surface them. */

export const tools = {
  list: (query?: string) => invoke<Tool[]>("list_tools", { query }),
  get: (id: number) => invoke<Tool>("get_tool", { id }),
  create: (tool: NewTool) => invoke<Tool>("create_tool", { tool }),
  update: (id: number, patch: ToolPatch) => invoke<Tool>("update_tool", { id, patch }),
  remove: (id: number) => invoke<void>("delete_tool", { id }),
};

export const projects = {
  list: (status?: ProjectStatus) => invoke<Project[]>("list_projects", { status }),
  create: (project: NewProject) => invoke<Project>("create_project", { project }),
  setStatus: (id: number, status: ProjectStatus) =>
    invoke<Project>("set_project_status", { id, status }),
  remove: (id: number) => invoke<void>("delete_project", { id }),
};

export const tasks = {
  list: (filter?: TaskFilter) => invoke<Task[]>("list_tasks", { filter }),
  listSubtasks: (parentId: number) => invoke<Task[]>("list_subtasks", { parentId }),
  create: (task: NewTask) => invoke<Task>("create_task", { task }),
  update: (id: number, patch: TaskPatch) => invoke<Task>("update_task", { id, patch }),
  remove: (id: number) => invoke<void>("delete_task", { id }),
  /** Recurring tasks roll forward to their next due date instead of closing. */
  complete: (id: number) => invoke<Task>("complete_task", { id }),
  setRecurrence: (rule: NewRecurrence) => invoke<Recurrence>("set_recurrence", { rule }),
};

/** Access bundles: what can be done in one trip, while the hood is up. */
export const bundles = {
  list: () => invoke<AccessBundle[]>("list_bundles"),
  create: (bundle: NewAccessBundle) => invoke<AccessBundle>("create_bundle", { bundle }),
  update: (id: number, patch: AccessBundlePatch) =>
    invoke<AccessBundle>("update_bundle", { id, patch }),
  remove: (id: number) => invoke<void>("delete_bundle", { id }),
  assign: (taskId: number, bundleId: number) =>
    invoke<void>("assign_task_to_bundle", { taskId, bundleId }),
  unassign: (taskId: number, bundleId: number) =>
    invoke<void>("unassign_task_from_bundle", { taskId, bundleId }),
  /** Bundles with open work, ranked by how much the trip buys you. */
  plan: () => invoke<BundlePlan[]>("bundle_plan"),
  /** Open tasks not yet grouped with anything. */
  unbundled: () => invoke<Task[]>("unbundled_tasks"),
};

export const materials = {
  list: (scope: { taskId?: number; projectId?: number }) =>
    invoke<Material[]>("list_materials", scope),
  create: (material: NewMaterial) => invoke<Material>("create_material", { material }),
  update: (id: number, patch: MaterialPatch) => invoke<Material>("update_material", { id, patch }),
  remove: (id: number) => invoke<void>("delete_material", { id }),
  /** One merged shopping list for a project, an access bundle, or a task. */
  shoppingList: (scope: ShoppingScope) => invoke<ShoppingLine[]>("shopping_list", { scope }),
  /** Tick a line off: its materials go on-hand and the item joins the tools. */
  check: (materialIds: number[], checked: boolean) =>
    invoke<ShoppingCheckResult>("check_shopping_item", { materialIds, checked }),
};

/** Work sessions: the job sheet for a hand-picked set of tasks, and the
 *  task↔tool links the "gather this" half of it is built from. */
export const session = {
  /** Nothing is stored — the sheet is assembled on every call. */
  build: (taskIds: number[]) => invoke<WorkSession>("work_session", { taskIds }),
  toolsFor: (taskId: number) => invoke<Tool[]>("list_task_tools", { taskId }),
  linkTool: (taskId: number, toolId: number) =>
    invoke<void>("link_task_tool", { taskId, toolId }),
  unlinkTool: (taskId: number, toolId: number) =>
    invoke<void>("unlink_task_tool", { taskId, toolId }),
};

export const steps = {
  list: (taskId: number) => invoke<Step[]>("list_steps", { taskId }),
  create: (step: NewStep) => invoke<Step>("create_step", { step }),
  update: (id: number, patch: StepPatch) => invoke<Step>("update_step", { id, patch }),
  remove: (id: number) => invoke<void>("delete_step", { id }),
  /** `ids` in their new order; positions are renumbered from zero. */
  reorder: (taskId: number, ids: number[]) => invoke<Step[]>("reorder_steps", { taskId, ids }),
};

/** Artifacts and the AI round-trip: export markdown, build a prompt to paste
 *  into any chat, and read the reply back in. */
export const artifacts = {
  /** Writes HOMESTEAD.md plus one file per project. Defaults to the app data
   *  directory when no directory is given. */
  export: (options?: { directory?: string; includeDone?: boolean }) =>
    invoke<ExportResult>("export_artifacts", options ?? {}),
  /** The same markdown, rendered but not written — keyed by relative path. */
  render: (includeDone?: boolean) =>
    invoke<Record<string, string>>("render_artifacts", { includeDone }),
  /** Text to paste into any AI. With no `taskIds`, every open task goes in. */
  prompt: (goal: PromptGoal, options?: { taskIds?: number[]; context?: string }) =>
    invoke<string>("build_prompt", { goal, ...options }),
  /** What pasting this reply back would change. Writes nothing. */
  previewImport: (text: string) => invoke<ImportPreview>("preview_import", { text }),
  /** Apply the reply. All of it lands or none of it does. */
  applyImport: (text: string) => invoke<ImportResult>("apply_import", { text }),
};

/** Command errors come back as plain strings, not Error instances. */
export function errorMessage(err: unknown): string {
  return typeof err === "string" ? err : err instanceof Error ? err.message : String(err);
}
