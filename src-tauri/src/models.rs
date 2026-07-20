use chrono::{NaiveDate, NaiveDateTime};
use diesel::prelude::*;
use serde::{Deserialize, Serialize};

use crate::schema::{access_bundles, materials, projects, recurrences, steps, tasks, tools};

// ---------------------------------------------------------------- tools

#[derive(Debug, Clone, Serialize, Queryable, Selectable, Identifiable)]
#[diesel(table_name = tools)]
#[diesel(check_for_backend(diesel::sqlite::Sqlite))]
#[serde(rename_all = "camelCase")]
pub struct Tool {
    pub id: i32,
    pub name: String,
    pub brand: Option<String>,
    pub model_number: Option<String>,
    pub serial_number: Option<String>,
    pub category: Option<String>,
    pub platform: Option<String>,
    pub storage_location: Option<String>,
    pub purchase_date: Option<NaiveDate>,
    pub purchase_price_cents: Option<i32>,
    pub quantity: i32,
    pub notes: Option<String>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

#[derive(Debug, Clone, Default, Deserialize, Insertable)]
#[diesel(table_name = tools)]
#[serde(rename_all = "camelCase")]
pub struct NewTool {
    pub name: String,
    pub brand: Option<String>,
    pub model_number: Option<String>,
    pub serial_number: Option<String>,
    pub category: Option<String>,
    pub platform: Option<String>,
    pub storage_location: Option<String>,
    pub purchase_date: Option<NaiveDate>,
    pub purchase_price_cents: Option<i32>,
    pub notes: Option<String>,
}

/// Partial update: fields left out (or `null`) are not written.
#[derive(Debug, Clone, Default, Deserialize, AsChangeset)]
#[diesel(table_name = tools)]
#[serde(rename_all = "camelCase")]
pub struct ToolPatch {
    pub name: Option<String>,
    pub brand: Option<String>,
    pub model_number: Option<String>,
    pub serial_number: Option<String>,
    pub category: Option<String>,
    pub platform: Option<String>,
    pub storage_location: Option<String>,
    pub purchase_date: Option<NaiveDate>,
    pub purchase_price_cents: Option<i32>,
    pub quantity: Option<i32>,
    pub notes: Option<String>,
}

// ------------------------------------------------------------- projects

#[derive(Debug, Clone, Serialize, Queryable, Selectable, Identifiable)]
#[diesel(table_name = projects)]
#[diesel(check_for_backend(diesel::sqlite::Sqlite))]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: i32,
    pub name: String,
    pub room: Option<String>,
    pub description: Option<String>,
    pub status: String,
    pub priority: i32,
    pub season: Option<String>,
    pub due_date: Option<NaiveDate>,
    pub budget_cents: Option<i32>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

#[derive(Debug, Clone, Default, Deserialize, Insertable)]
#[diesel(table_name = projects)]
#[serde(rename_all = "camelCase")]
pub struct NewProject {
    pub name: String,
    pub room: Option<String>,
    pub description: Option<String>,
    pub season: Option<String>,
    pub due_date: Option<NaiveDate>,
    pub budget_cents: Option<i32>,
}

// ---------------------------------------------------------------- tasks

#[derive(Debug, Clone, Serialize, Queryable, Selectable, Identifiable)]
#[diesel(table_name = tasks)]
#[diesel(check_for_backend(diesel::sqlite::Sqlite))]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: i32,
    pub project_id: Option<i32>,
    pub parent_task_id: Option<i32>,
    pub title: String,
    pub notes: Option<String>,
    pub room: Option<String>,
    pub status: String,
    pub priority: i32,
    pub season: Option<String>,
    pub due_date: Option<NaiveDate>,
    pub estimated_cost_cents: Option<i32>,
    pub actual_cost_cents: Option<i32>,
    pub position: i32,
    pub completed_at: Option<NaiveDateTime>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
    /// 1 = hand tools and patience .. 5 = licensed trade.
    pub skill_level: Option<i32>,
    /// 1 = cosmetic .. 5 = prevents damage or failure.
    pub impact: Option<i32>,
    pub diy_minutes: Option<i32>,
    pub diy_cost_cents: Option<i32>,
    pub contractor_cost_low_cents: Option<i32>,
    pub contractor_cost_high_cents: Option<i32>,
    pub permit_required: bool,
}

#[derive(Debug, Clone, Default, Deserialize, Insertable)]
#[diesel(table_name = tasks)]
#[serde(rename_all = "camelCase")]
pub struct NewTask {
    pub project_id: Option<i32>,
    pub parent_task_id: Option<i32>,
    pub title: String,
    pub notes: Option<String>,
    pub room: Option<String>,
    pub season: Option<String>,
    pub due_date: Option<NaiveDate>,
    pub estimated_cost_cents: Option<i32>,
    pub skill_level: Option<i32>,
    pub impact: Option<i32>,
    pub diy_minutes: Option<i32>,
    pub diy_cost_cents: Option<i32>,
    pub contractor_cost_low_cents: Option<i32>,
    pub contractor_cost_high_cents: Option<i32>,
    pub permit_required: Option<bool>,
}

#[derive(Debug, Clone, Default, Deserialize, AsChangeset)]
#[diesel(table_name = tasks)]
#[serde(rename_all = "camelCase")]
pub struct TaskPatch {
    pub project_id: Option<i32>,
    pub title: Option<String>,
    pub notes: Option<String>,
    pub room: Option<String>,
    pub status: Option<String>,
    pub priority: Option<i32>,
    pub season: Option<String>,
    pub due_date: Option<NaiveDate>,
    pub estimated_cost_cents: Option<i32>,
    pub actual_cost_cents: Option<i32>,
    pub position: Option<i32>,
    pub skill_level: Option<i32>,
    pub impact: Option<i32>,
    pub diy_minutes: Option<i32>,
    pub diy_cost_cents: Option<i32>,
    pub contractor_cost_low_cents: Option<i32>,
    pub contractor_cost_high_cents: Option<i32>,
    pub permit_required: Option<bool>,
}

/// Filters for the task list view. All fields are optional and AND-ed together.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskFilter {
    pub project_id: Option<i32>,
    pub room: Option<String>,
    pub status: Option<String>,
    pub season: Option<String>,
    /// Only tasks due on or before this date.
    pub due_before: Option<NaiveDate>,
    /// When true, subtasks are excluded and only top-level tasks are returned.
    pub top_level_only: Option<bool>,
}

// ---------------------------------------------------------- recurrences

#[derive(Debug, Clone, Serialize, Queryable, Selectable, Identifiable, Associations)]
#[diesel(table_name = recurrences)]
#[diesel(belongs_to(Task))]
#[diesel(check_for_backend(diesel::sqlite::Sqlite))]
#[serde(rename_all = "camelCase")]
pub struct Recurrence {
    pub id: i32,
    pub task_id: i32,
    pub interval_unit: String,
    pub interval_count: i32,
    pub anchor_to_completion: bool,
    pub last_completed_on: Option<NaiveDate>,
    pub next_due_on: Option<NaiveDate>,
    pub active: bool,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

#[derive(Debug, Clone, Deserialize, Insertable)]
#[diesel(table_name = recurrences)]
#[serde(rename_all = "camelCase")]
pub struct NewRecurrence {
    pub task_id: i32,
    pub interval_unit: String,
    pub interval_count: i32,
    pub anchor_to_completion: Option<bool>,
    pub next_due_on: Option<NaiveDate>,
}

// -------------------------------------------------------- access bundles

/// A state the house has to be put into before any of its tasks can start:
/// ceiling open, water main off, ladder on the roof. The setup cost is paid
/// once per trip, which is the whole argument for doing the bundle at once.
#[derive(Debug, Clone, Serialize, Queryable, Selectable, Identifiable)]
#[diesel(table_name = access_bundles)]
#[diesel(check_for_backend(diesel::sqlite::Sqlite))]
#[serde(rename_all = "camelCase")]
pub struct AccessBundle {
    pub id: i32,
    pub slug: String,
    pub name: String,
    pub description: Option<String>,
    pub room: Option<String>,
    pub preconditions: Option<String>,
    pub setup_minutes: Option<i32>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

#[derive(Debug, Clone, Default, Deserialize, Insertable)]
#[diesel(table_name = access_bundles)]
#[serde(rename_all = "camelCase")]
pub struct NewAccessBundle {
    /// Left blank, the command derives it from `name`.
    pub slug: Option<String>,
    pub name: String,
    pub description: Option<String>,
    pub room: Option<String>,
    pub preconditions: Option<String>,
    pub setup_minutes: Option<i32>,
}

#[derive(Debug, Clone, Default, Deserialize, AsChangeset)]
#[diesel(table_name = access_bundles)]
#[serde(rename_all = "camelCase")]
pub struct AccessBundlePatch {
    pub name: Option<String>,
    pub description: Option<String>,
    pub room: Option<String>,
    pub preconditions: Option<String>,
    pub setup_minutes: Option<i32>,
}

// ------------------------------------------------------------ materials

/// A planned bill-of-materials line. Distinct from `parts`, which records what
/// was actually ordered; a material is an estimate input, a part is a receipt.
#[derive(Debug, Clone, Serialize, Queryable, Selectable, Identifiable)]
#[diesel(table_name = materials)]
#[diesel(check_for_backend(diesel::sqlite::Sqlite))]
#[serde(rename_all = "camelCase")]
pub struct Material {
    pub id: i32,
    pub task_id: Option<i32>,
    pub project_id: Option<i32>,
    pub name: String,
    pub spec: Option<String>,
    pub quantity: f64,
    pub unit: String,
    pub unit_cost_cents: Option<i32>,
    pub vendor: Option<String>,
    pub sku: Option<String>,
    pub url: Option<String>,
    pub on_hand: bool,
    pub notes: Option<String>,
    pub position: i32,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

impl Material {
    /// Extended cost in cents, or `None` when the unit cost is unknown.
    /// Anything already on hand contributes nothing to a shopping estimate.
    pub fn line_total_cents(&self) -> Option<i32> {
        if self.on_hand {
            return Some(0);
        }
        let unit = self.unit_cost_cents?;
        Some((f64::from(unit) * self.quantity).round() as i32)
    }
}

#[derive(Debug, Clone, Default, Deserialize, Insertable)]
#[diesel(table_name = materials)]
#[serde(rename_all = "camelCase")]
pub struct NewMaterial {
    pub task_id: Option<i32>,
    pub project_id: Option<i32>,
    pub name: String,
    pub spec: Option<String>,
    pub quantity: Option<f64>,
    pub unit: Option<String>,
    pub unit_cost_cents: Option<i32>,
    pub vendor: Option<String>,
    pub sku: Option<String>,
    pub url: Option<String>,
    pub on_hand: Option<bool>,
    pub notes: Option<String>,
    pub position: Option<i32>,
}

#[derive(Debug, Clone, Default, Deserialize, AsChangeset)]
#[diesel(table_name = materials)]
#[serde(rename_all = "camelCase")]
pub struct MaterialPatch {
    pub name: Option<String>,
    pub spec: Option<String>,
    pub quantity: Option<f64>,
    pub unit: Option<String>,
    pub unit_cost_cents: Option<i32>,
    pub vendor: Option<String>,
    pub sku: Option<String>,
    pub url: Option<String>,
    pub on_hand: Option<bool>,
    pub notes: Option<String>,
    pub position: Option<i32>,
}

// ---------------------------------------------------------------- steps

/// One line of a task's walkthrough. Per-step minutes keep the task total
/// auditable instead of a single guessed number.
#[derive(Debug, Clone, Serialize, Queryable, Selectable, Identifiable, Associations)]
#[diesel(table_name = steps)]
#[diesel(belongs_to(Task))]
#[diesel(check_for_backend(diesel::sqlite::Sqlite))]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub id: i32,
    pub task_id: i32,
    pub position: i32,
    pub instruction: String,
    pub minutes: Option<i32>,
    pub skill_level: Option<i32>,
    pub warning: Option<String>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

#[derive(Debug, Clone, Default, Deserialize, Insertable)]
#[diesel(table_name = steps)]
#[serde(rename_all = "camelCase")]
pub struct NewStep {
    pub task_id: i32,
    pub position: Option<i32>,
    pub instruction: String,
    pub minutes: Option<i32>,
    pub skill_level: Option<i32>,
    pub warning: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, AsChangeset)]
#[diesel(table_name = steps)]
#[serde(rename_all = "camelCase")]
pub struct StepPatch {
    pub position: Option<i32>,
    pub instruction: Option<String>,
    pub minutes: Option<i32>,
    pub skill_level: Option<i32>,
    pub warning: Option<String>,
}
