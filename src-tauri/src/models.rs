use chrono::{NaiveDate, NaiveDateTime};
use diesel::prelude::*;
use serde::{Deserialize, Serialize};

use crate::schema::{projects, recurrences, tasks, tools};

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
