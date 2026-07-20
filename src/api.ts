import { invoke } from "@tauri-apps/api/core";

import type {
  NewProject,
  NewRecurrence,
  NewTask,
  NewTool,
  Project,
  ProjectStatus,
  Recurrence,
  Task,
  TaskFilter,
  TaskPatch,
  Tool,
  ToolPatch,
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

/** Command errors come back as plain strings, not Error instances. */
export function errorMessage(err: unknown): string {
  return typeof err === "string" ? err : err instanceof Error ? err.message : String(err);
}
