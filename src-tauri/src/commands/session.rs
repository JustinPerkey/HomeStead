//! Work sessions: pick a handful of tasks, get the sheet you actually work
//! from. Everything here is derived — a session is not stored, it is assembled
//! from the tasks you ticked, so closing the window loses nothing.
//!
//! The tool half of it rides on `task_tools`, the link between a task and the
//! things in your library it needs.

use std::collections::BTreeMap;

use diesel::prelude::*;
use serde::Serialize;
use tauri::State;

use super::materials::{lines_for_tasks, ShoppingLine};
use super::AppState;
use crate::error::{Error, Result};
use crate::models::{AccessBundle, Step, Task, Tool};
use crate::schema::{access_bundles, projects, steps, task_bundles, task_tools, tasks, tools};

/// The tools a task needs, by name.
#[tauri::command]
pub fn list_task_tools(state: State<'_, AppState>, task_id: i32) -> Result<Vec<Tool>> {
    let mut conn = state.conn()?;
    Ok(task_tools::table
        .inner_join(tools::table.on(tools::id.eq(task_tools::tool_id)))
        .filter(task_tools::task_id.eq(task_id))
        .order(tools::name.asc())
        .select(Tool::as_select())
        .load(&mut conn)?)
}

/// Idempotent, like bundle assignment: linking twice is not an error.
#[tauri::command]
pub fn link_task_tool(state: State<'_, AppState>, task_id: i32, tool_id: i32) -> Result<()> {
    let mut conn = state.conn()?;
    diesel::insert_into(task_tools::table)
        .values((
            task_tools::task_id.eq(task_id),
            task_tools::tool_id.eq(tool_id),
        ))
        .on_conflict_do_nothing()
        .execute(&mut conn)?;
    Ok(())
}

#[tauri::command]
pub fn unlink_task_tool(state: State<'_, AppState>, task_id: i32, tool_id: i32) -> Result<()> {
    let mut conn = state.conn()?;
    diesel::delete(
        task_tools::table
            .filter(task_tools::task_id.eq(task_id))
            .filter(task_tools::tool_id.eq(tool_id)),
    )
    .execute(&mut conn)?;
    Ok(())
}

/// One sitting's worth of work: what to read first, what to carry in, what to
/// buy, and the instructions in the order they get done.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkSession {
    /// The chosen tasks, in the order the sheet walks them.
    pub tasks: Vec<SessionTask>,
    /// Every linked tool, deduped across the tasks that need it.
    pub tools: Vec<SessionTool>,
    /// The merged buy list, same rules as any other shopping list.
    pub materials: Vec<ShoppingLine>,
    /// Access setups shared by these tasks, and what has to be true first.
    pub preconditions: Vec<Precondition>,
    /// Task titles that need a permit — read before the tools come out.
    pub permits: Vec<String>,
    /// Estimated minutes, including each bundle's setup, counted once.
    pub total_minutes: i32,
    pub total_steps: i32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionTask {
    #[serde(flatten)]
    pub task: Task,
    pub steps: Vec<Step>,
    /// The task estimate, falling back to the sum of its steps.
    pub minutes: Option<i32>,
    /// Project name, for telling two similar tasks apart on the sheet.
    pub project: Option<String>,
    /// Ids of the tools this task in particular calls for.
    pub tool_ids: Vec<i32>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionTool {
    #[serde(flatten)]
    pub tool: Tool,
    /// Which of the session's tasks asked for it.
    pub task_ids: Vec<i32>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Precondition {
    pub bundle: String,
    /// The bundle's own preconditions text, when it has one.
    pub text: Option<String>,
    pub setup_minutes: Option<i32>,
}

/// Assemble the sheet for a hand-picked set of tasks. Ids that no longer exist
/// are dropped rather than failing the whole session — the picker's list can be
/// a moment out of date.
#[tauri::command]
pub fn work_session(state: State<'_, AppState>, task_ids: Vec<i32>) -> Result<WorkSession> {
    let mut conn = state.conn()?;
    build(&mut conn, &task_ids)
}

fn build(conn: &mut SqliteConnection, task_ids: &[i32]) -> Result<WorkSession> {
    if task_ids.is_empty() {
        return Err(Error::Invalid("pick at least one task to work on".into()));
    }

    let found: Vec<Task> = tasks::table
        .filter(tasks::id.eq_any(task_ids.to_vec()))
        .select(Task::as_select())
        .load(conn)?;
    if found.is_empty() {
        return Err(Error::NotFound("none of those tasks".into()));
    }

    // Keep the caller's order: the sheet reads top to bottom, and whoever built
    // the selection (a bundle's ranking, or the user's own picking) decided it.
    let mut by_id: BTreeMap<i32, Task> = found.into_iter().map(|task| (task.id, task)).collect();
    let ordered: Vec<Task> = task_ids
        .iter()
        .filter_map(|id| by_id.remove(id))
        .collect();
    let live_ids: Vec<i32> = ordered.iter().map(|task| task.id).collect();

    let mut walkthroughs: BTreeMap<i32, Vec<Step>> = BTreeMap::new();
    for step in steps::table
        .filter(steps::task_id.eq_any(live_ids.clone()))
        .order((steps::task_id.asc(), steps::position.asc(), steps::id.asc()))
        .select(Step::as_select())
        .load::<Step>(conn)?
    {
        walkthroughs.entry(step.task_id).or_default().push(step);
    }

    let names: BTreeMap<i32, String> = projects::table
        .select((projects::id, projects::name))
        .load::<(i32, String)>(conn)?
        .into_iter()
        .collect();

    // Tool links, gathered once and then split two ways: per task for the
    // walkthrough, and deduped across the session for the gather list.
    let links: Vec<(i32, Tool)> = task_tools::table
        .inner_join(tools::table.on(tools::id.eq(task_tools::tool_id)))
        .filter(task_tools::task_id.eq_any(live_ids.clone()))
        .order(tools::name.asc())
        .select((task_tools::task_id, Tool::as_select()))
        .load(conn)?;

    let mut gathered: Vec<SessionTool> = Vec::new();
    for (task_id, tool) in &links {
        match gathered.iter_mut().find(|entry| entry.tool.id == tool.id) {
            Some(entry) => entry.task_ids.push(*task_id),
            None => gathered.push(SessionTool {
                tool: tool.clone(),
                task_ids: vec![*task_id],
            }),
        }
    }

    let session_tasks: Vec<SessionTask> = ordered
        .into_iter()
        .map(|task| {
            let steps = walkthroughs.remove(&task.id).unwrap_or_default();
            SessionTask {
                // Same rule as the planner: the estimate wins, steps fill in.
                minutes: task.diy_minutes.or_else(|| {
                    let total: i32 = steps.iter().filter_map(|step| step.minutes).sum();
                    (total > 0).then_some(total)
                }),
                project: task.project_id.and_then(|id| names.get(&id).cloned()),
                tool_ids: links
                    .iter()
                    .filter(|(linked, _)| *linked == task.id)
                    .map(|(_, tool)| tool.id)
                    .collect(),
                steps,
                task,
            }
        })
        .collect();

    // Every bundle any chosen task belongs to. Its setup is paid once for the
    // trip no matter how many of its tasks came along.
    let bundles: Vec<AccessBundle> = access_bundles::table
        .filter(
            access_bundles::id.eq_any(
                task_bundles::table
                    .filter(task_bundles::task_id.eq_any(live_ids.clone()))
                    .select(task_bundles::bundle_id),
            ),
        )
        .order(access_bundles::name.asc())
        .select(AccessBundle::as_select())
        .load(conn)?;

    let setup: i32 = bundles.iter().filter_map(|b| b.setup_minutes).sum();
    let total_minutes =
        setup + session_tasks.iter().filter_map(|task| task.minutes).sum::<i32>();

    Ok(WorkSession {
        preconditions: bundles
            .into_iter()
            .filter(|bundle| bundle.preconditions.is_some() || bundle.setup_minutes.is_some())
            .map(|bundle| Precondition {
                bundle: bundle.name,
                text: bundle.preconditions,
                setup_minutes: bundle.setup_minutes,
            })
            .collect(),
        permits: session_tasks
            .iter()
            .filter(|entry| entry.task.permit_required)
            .map(|entry| entry.task.title.clone())
            .collect(),
        total_steps: session_tasks.iter().map(|task| task.steps.len() as i32).sum(),
        total_minutes,
        materials: lines_for_tasks(conn, &live_ids)?,
        tools: gathered,
        tasks: session_tasks,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{test_pool, DbConn};
    use crate::models::{NewMaterial, NewStep, NewTask, NewTool};
    use crate::schema::materials;

    fn task(conn: &mut DbConn, title: &str, minutes: Option<i32>) -> Task {
        diesel::insert_into(tasks::table)
            .values(NewTask {
                title: title.into(),
                diy_minutes: minutes,
                ..Default::default()
            })
            .returning(Task::as_returning())
            .get_result(conn)
            .unwrap()
    }

    fn tool(conn: &mut DbConn, name: &str) -> Tool {
        diesel::insert_into(tools::table)
            .values(NewTool {
                name: name.into(),
                ..Default::default()
            })
            .returning(Tool::as_returning())
            .get_result(conn)
            .unwrap()
    }

    fn link(conn: &mut DbConn, task_id: i32, tool_id: i32) {
        diesel::insert_into(task_tools::table)
            .values((
                task_tools::task_id.eq(task_id),
                task_tools::tool_id.eq(tool_id),
            ))
            .on_conflict_do_nothing()
            .execute(conn)
            .unwrap();
    }

    fn step(conn: &mut DbConn, task_id: i32, position: i32, instruction: &str) {
        diesel::insert_into(steps::table)
            .values(NewStep {
                task_id,
                position: Some(position),
                instruction: instruction.into(),
                ..Default::default()
            })
            .execute(conn)
            .unwrap();
    }

    /// The whole point of the gather list: carry the driver in once, not twice.
    #[test]
    fn a_tool_two_tasks_need_is_listed_once() {
        let pool = test_pool();
        let mut conn = pool.get().unwrap();
        let fan = task(&mut conn, "Replace the fan", Some(90));
        let outlet = task(&mut conn, "Swap the outlet", Some(30));
        let driver = tool(&mut conn, "Impact driver");
        link(&mut conn, fan.id, driver.id);
        link(&mut conn, outlet.id, driver.id);

        let session = build(&mut conn, &[fan.id, outlet.id]).unwrap();

        assert_eq!(session.tools.len(), 1);
        assert_eq!(session.tools[0].task_ids, vec![fan.id, outlet.id]);
        assert_eq!(session.total_minutes, 120);
    }

    #[test]
    fn steps_stay_with_their_task_and_in_order() {
        let pool = test_pool();
        let mut conn = pool.get().unwrap();
        let first = task(&mut conn, "Kill the breaker", None);
        let second = task(&mut conn, "Pull the fixture", None);
        step(&mut conn, second.id, 1, "Drop the trim");
        step(&mut conn, second.id, 0, "Unscrew the housing");
        step(&mut conn, first.id, 0, "Flip 14 and test");

        // Asked for in the order the user picked, not the order they were made.
        let session = build(&mut conn, &[second.id, first.id]).unwrap();

        assert_eq!(session.tasks[0].task.id, second.id);
        assert_eq!(
            session.tasks[0]
                .steps
                .iter()
                .map(|s| s.instruction.as_str())
                .collect::<Vec<_>>(),
            vec!["Unscrew the housing", "Drop the trim"]
        );
        assert_eq!(session.total_steps, 3);
    }

    /// A task with no estimate borrows its steps' minutes, same as the planner.
    #[test]
    fn minutes_fall_back_to_the_walkthrough() {
        let pool = test_pool();
        let mut conn = pool.get().unwrap();
        let job = task(&mut conn, "Re-seat the flange", None);
        diesel::insert_into(steps::table)
            .values(NewStep {
                task_id: job.id,
                instruction: "Pull the toilet".into(),
                minutes: Some(25),
                ..Default::default()
            })
            .execute(&mut conn)
            .unwrap();

        let session = build(&mut conn, &[job.id]).unwrap();
        assert_eq!(session.tasks[0].minutes, Some(25));
        assert_eq!(session.total_minutes, 25);
    }

    #[test]
    fn materials_merge_across_the_chosen_tasks() {
        let pool = test_pool();
        let mut conn = pool.get().unwrap();
        let one = task(&mut conn, "Seal the vent", None);
        let two = task(&mut conn, "Seal the plate", None);
        for task_id in [one.id, two.id] {
            diesel::insert_into(materials::table)
                .values(NewMaterial {
                    task_id: Some(task_id),
                    name: "Foam sealant".into(),
                    quantity: Some(2.0),
                    unit: Some("can".into()),
                    unit_cost_cents: Some(700),
                    ..Default::default()
                })
                .execute(&mut conn)
                .unwrap();
        }

        let session = build(&mut conn, &[one.id, two.id]).unwrap();

        assert_eq!(session.materials.len(), 1);
        assert_eq!(session.materials[0].quantity, 4.0);
    }

    /// The picker's list can go stale between render and click; a task deleted
    /// in the meantime shouldn't take the whole session down with it.
    #[test]
    fn a_stale_id_is_dropped_not_fatal() {
        let pool = test_pool();
        let mut conn = pool.get().unwrap();
        let real = task(&mut conn, "Caulk the tub", Some(20));

        let session = build(&mut conn, &[real.id, 9999]).unwrap();

        assert_eq!(session.tasks.len(), 1);
        assert_eq!(session.tasks[0].task.id, real.id);
    }

    #[test]
    fn an_empty_pick_is_rejected() {
        let pool = test_pool();
        let mut conn = pool.get().unwrap();
        assert!(build(&mut conn, &[]).is_err());
    }
}
