use chrono::{NaiveDate, NaiveDateTime, Utc};
use diesel::prelude::*;
use diesel::upsert::excluded;
use tauri::State;

use super::{now, AppState};
use crate::error::{Error, Result};
use crate::models::{NewRecurrence, NewTask, Recurrence, Task, TaskFilter, TaskPatch};
use crate::recurrence;
use crate::schema::{recurrences, tasks};

const TASK_STATUSES: [&str; 5] = ["todo", "in_progress", "blocked", "done", "skipped"];

#[tauri::command]
pub fn list_tasks(state: State<'_, AppState>, filter: Option<TaskFilter>) -> Result<Vec<Task>> {
    let filter = filter.unwrap_or_default();
    let mut conn = state.conn()?;
    let mut q = tasks::table.into_boxed();

    if let Some(project_id) = filter.project_id {
        q = q.filter(tasks::project_id.eq(project_id));
    }
    if let Some(room) = filter.room {
        q = q.filter(tasks::room.eq(room));
    }
    if let Some(status) = filter.status {
        q = q.filter(tasks::status.eq(status));
    }
    if let Some(season) = filter.season {
        q = q.filter(tasks::season.eq(season));
    }
    if let Some(due_before) = filter.due_before {
        q = q.filter(tasks::due_date.le(due_before));
    }
    if filter.top_level_only.unwrap_or(false) {
        q = q.filter(tasks::parent_task_id.is_null());
    }

    Ok(q.order((
        tasks::due_date.asc(),
        tasks::priority.desc(),
        tasks::position.asc(),
    ))
    .select(Task::as_select())
    .load(&mut conn)?)
}

/// Direct children of `parent_id`, in display order.
#[tauri::command]
pub fn list_subtasks(state: State<'_, AppState>, parent_id: i32) -> Result<Vec<Task>> {
    let mut conn = state.conn()?;
    Ok(tasks::table
        .filter(tasks::parent_task_id.eq(parent_id))
        .order((tasks::position.asc(), tasks::id.asc()))
        .select(Task::as_select())
        .load(&mut conn)?)
}

#[tauri::command]
pub fn create_task(state: State<'_, AppState>, task: NewTask) -> Result<Task> {
    if task.title.trim().is_empty() {
        return Err(Error::Invalid("task title is required".into()));
    }
    let mut conn = state.conn()?;
    Ok(diesel::insert_into(tasks::table)
        .values(&task)
        .returning(Task::as_returning())
        .get_result(&mut conn)?)
}

#[tauri::command]
pub fn update_task(state: State<'_, AppState>, id: i32, patch: TaskPatch) -> Result<Task> {
    if let Some(status) = patch.status.as_deref() {
        if !TASK_STATUSES.contains(&status) {
            return Err(Error::Invalid(format!(
                "unknown task status '{status}' (expected one of {})",
                TASK_STATUSES.join(", ")
            )));
        }
    }

    let mut conn = state.conn()?;
    diesel::update(tasks::table.find(id))
        .set((&patch, tasks::updated_at.eq(now())))
        .returning(Task::as_returning())
        .get_result(&mut conn)
        .optional()?
        .ok_or_else(|| Error::NotFound(format!("task {id}")))
}

#[tauri::command]
pub fn delete_task(state: State<'_, AppState>, id: i32) -> Result<()> {
    let mut conn = state.conn()?;
    let deleted = diesel::delete(tasks::table.find(id)).execute(&mut conn)?;
    if deleted == 0 {
        return Err(Error::NotFound(format!("task {id}")));
    }
    Ok(())
}

/// Attach a recurrence schedule to an existing task.
#[tauri::command]
pub fn set_recurrence(state: State<'_, AppState>, rule: NewRecurrence) -> Result<Recurrence> {
    // Validate the unit and count up front so a bad rule never reaches the table.
    let seed = rule.next_due_on.unwrap_or_else(|| Utc::now().date_naive());
    recurrence::advance(seed, &rule.interval_unit, rule.interval_count)?;

    let mut conn = state.conn()?;
    Ok(diesel::insert_into(recurrences::table)
        .values(&rule)
        .on_conflict(recurrences::task_id)
        .do_update()
        .set((
            recurrences::interval_unit.eq(excluded(recurrences::interval_unit)),
            recurrences::interval_count.eq(excluded(recurrences::interval_count)),
            recurrences::next_due_on.eq(excluded(recurrences::next_due_on)),
            recurrences::active.eq(true),
            recurrences::updated_at.eq(now()),
        ))
        .returning(Recurrence::as_returning())
        .get_result(&mut conn)?)
}

/// Mark a task done. If it recurs, it is rolled forward to its next due date
/// instead of staying closed, so maintenance never falls off the list.
#[tauri::command]
pub fn complete_task(state: State<'_, AppState>, id: i32) -> Result<Task> {
    let today = Utc::now().date_naive();
    let timestamp = now();
    let mut conn = state.conn()?;

    conn.transaction::<Task, Error, _>(|conn| {
        let task: Task = tasks::table
            .find(id)
            .select(Task::as_select())
            .first(conn)
            .optional()?
            .ok_or_else(|| Error::NotFound(format!("task {id}")))?;

        let rule: Option<Recurrence> = recurrences::table
            .filter(recurrences::task_id.eq(id))
            .filter(recurrences::active.eq(true))
            .select(Recurrence::as_select())
            .first(conn)
            .optional()?;

        let Some(rule) = rule else {
            return close_task(conn, id, timestamp);
        };

        // Completion-anchored schedules (HVAC filters) measure from today;
        // calendar-anchored ones (spring irrigation check) keep their cadence
        // even if the task was done late.
        let base = if rule.anchor_to_completion {
            today
        } else {
            rule.next_due_on.or(task.due_date).unwrap_or(today)
        };
        let next_due = recurrence::advance(base, &rule.interval_unit, rule.interval_count)?;

        diesel::update(recurrences::table.find(rule.id))
            .set((
                recurrences::last_completed_on.eq(Some(today)),
                recurrences::next_due_on.eq(Some(next_due)),
                recurrences::updated_at.eq(timestamp),
            ))
            .execute(conn)?;

        reopen_task(conn, id, next_due, timestamp)
    })
}

fn close_task(conn: &mut SqliteConnection, id: i32, timestamp: NaiveDateTime) -> Result<Task> {
    Ok(diesel::update(tasks::table.find(id))
        .set((
            tasks::status.eq("done"),
            tasks::completed_at.eq(Some(timestamp)),
            tasks::updated_at.eq(timestamp),
        ))
        .returning(Task::as_returning())
        .get_result(conn)?)
}

fn reopen_task(
    conn: &mut SqliteConnection,
    id: i32,
    next_due: NaiveDate,
    timestamp: NaiveDateTime,
) -> Result<Task> {
    Ok(diesel::update(tasks::table.find(id))
        .set((
            tasks::status.eq("todo"),
            tasks::completed_at.eq(None::<NaiveDateTime>),
            tasks::due_date.eq(Some(next_due)),
            tasks::updated_at.eq(timestamp),
        ))
        .returning(Task::as_returning())
        .get_result(conn)?)
}
