//! The step-by-step walkthrough that makes up the body of a project artifact.

use diesel::prelude::*;
use tauri::State;

use super::{now, AppState};
use crate::error::{Error, Result};
use crate::models::{NewStep, Step, StepPatch};
use crate::schema::steps;

#[tauri::command]
pub fn list_steps(state: State<'_, AppState>, task_id: i32) -> Result<Vec<Step>> {
    let mut conn = state.conn()?;
    Ok(steps::table
        .filter(steps::task_id.eq(task_id))
        .order((steps::position.asc(), steps::id.asc()))
        .select(Step::as_select())
        .load(&mut conn)?)
}

#[tauri::command]
pub fn create_step(state: State<'_, AppState>, step: NewStep) -> Result<Step> {
    if step.instruction.trim().is_empty() {
        return Err(Error::Invalid("step instruction is required".into()));
    }

    let mut conn = state.conn()?;
    // Default to the end of the list rather than position 0, where a new step
    // would silently tie with the first one.
    let position = match step.position {
        Some(position) => position,
        None => next_position(&mut conn, step.task_id)?,
    };

    Ok(diesel::insert_into(steps::table)
        .values(NewStep {
            position: Some(position),
            ..step
        })
        .returning(Step::as_returning())
        .get_result(&mut conn)?)
}

#[tauri::command]
pub fn update_step(state: State<'_, AppState>, id: i32, patch: StepPatch) -> Result<Step> {
    let mut conn = state.conn()?;
    diesel::update(steps::table.find(id))
        .set((&patch, steps::updated_at.eq(now())))
        .returning(Step::as_returning())
        .get_result(&mut conn)
        .optional()?
        .ok_or_else(|| Error::NotFound(format!("step {id}")))
}

#[tauri::command]
pub fn delete_step(state: State<'_, AppState>, id: i32) -> Result<()> {
    let mut conn = state.conn()?;
    let deleted = diesel::delete(steps::table.find(id)).execute(&mut conn)?;
    if deleted == 0 {
        return Err(Error::NotFound(format!("step {id}")));
    }
    Ok(())
}

/// Rewrite the whole walkthrough in one shot: `ids` in their new order.
/// Positions are renumbered from zero so gaps from deletions don't accumulate.
#[tauri::command]
pub fn reorder_steps(state: State<'_, AppState>, task_id: i32, ids: Vec<i32>) -> Result<Vec<Step>> {
    let mut conn = state.conn()?;
    reorder(&mut conn, task_id, &ids)
}

fn reorder(conn: &mut crate::db::DbConn, task_id: i32, ids: &[i32]) -> Result<Vec<Step>> {
    let timestamp = now();

    conn.transaction::<Vec<Step>, Error, _>(|conn| {
        for (position, id) in ids.iter().enumerate() {
            let updated = diesel::update(
                steps::table
                    .find(id)
                    // Scoped to the task so a stale id from another task can't
                    // be dragged in by a reorder.
                    .filter(steps::task_id.eq(task_id)),
            )
            .set((
                steps::position.eq(position as i32),
                steps::updated_at.eq(timestamp),
            ))
            .execute(conn)?;

            if updated == 0 {
                return Err(Error::NotFound(format!("step {id} on task {task_id}")));
            }
        }

        Ok(steps::table
            .filter(steps::task_id.eq(task_id))
            .order((steps::position.asc(), steps::id.asc()))
            .select(Step::as_select())
            .load(conn)?)
    })
}

fn next_position(conn: &mut crate::db::DbConn, task_id: i32) -> Result<i32> {
    let highest: Option<i32> = steps::table
        .filter(steps::task_id.eq(task_id))
        .select(diesel::dsl::max(steps::position))
        .first(conn)?;
    Ok(highest.map_or(0, |p| p + 1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{test_pool, DbConn};
    use crate::models::{NewTask, Task};
    use crate::schema::tasks;

    fn seed(conn: &mut DbConn) -> i32 {
        let task: Task = diesel::insert_into(tasks::table)
            .values(NewTask {
                title: "Replace exhaust fan".into(),
                ..Default::default()
            })
            .returning(Task::as_returning())
            .get_result(conn)
            .unwrap();

        for (index, instruction) in ["Kill the breaker", "Drop the housing", "Reconnect the duct"]
            .iter()
            .enumerate()
        {
            diesel::insert_into(steps::table)
                .values(NewStep {
                    task_id: task.id,
                    position: Some(index as i32),
                    instruction: (*instruction).into(),
                    ..Default::default()
                })
                .execute(conn)
                .unwrap();
        }

        task.id
    }

    #[test]
    fn steps_append_to_the_end_by_default() {
        let pool = test_pool();
        let mut conn = pool.get().unwrap();
        let task_id = seed(&mut conn);

        assert_eq!(next_position(&mut conn, task_id).unwrap(), 3);
    }

    #[test]
    fn reordering_renumbers_from_zero() {
        let pool = test_pool();
        let mut conn = pool.get().unwrap();
        let task_id = seed(&mut conn);

        let ids: Vec<i32> = steps::table
            .filter(steps::task_id.eq(task_id))
            .order(steps::position.asc())
            .select(steps::id)
            .load(&mut conn)
            .unwrap();

        // Move the last step to the front.
        let steps = reorder(&mut conn, task_id, &[ids[2], ids[0], ids[1]]).unwrap();

        assert_eq!(steps[0].instruction, "Reconnect the duct");
        assert_eq!(
            steps.iter().map(|s| s.position).collect::<Vec<_>>(),
            vec![0, 1, 2]
        );
    }

    #[test]
    fn reordering_rejects_a_step_from_another_task() {
        let pool = test_pool();
        let mut conn = pool.get().unwrap();
        let task_id = seed(&mut conn);
        let other_task_id = seed(&mut conn);

        let stranger: i32 = steps::table
            .filter(steps::task_id.eq(other_task_id))
            .select(steps::id)
            .first(&mut conn)
            .unwrap();

        let err = reorder(&mut conn, task_id, &[stranger]).unwrap_err();
        assert!(matches!(err, Error::NotFound(_)), "got {err:?}");
    }

    #[test]
    fn deleting_a_task_takes_its_steps_with_it() {
        let pool = test_pool();
        let mut conn = pool.get().unwrap();
        let task_id = seed(&mut conn);

        diesel::delete(tasks::table.find(task_id))
            .execute(&mut conn)
            .unwrap();

        assert_eq!(steps::table.count().get_result::<i64>(&mut conn).unwrap(), 0);
    }
}
