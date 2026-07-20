//! Access bundles: the "while the hood is up" grouping, and the ranked plan
//! built on top of it.

use diesel::prelude::*;
use serde::Serialize;
use tauri::State;

use super::{now, AppState};
use crate::artifact::{self, TaskView};
use crate::db::DbConn;
use crate::error::{Error, Result};
use crate::interchange::slugify;
use crate::models::{AccessBundle, AccessBundlePatch, NewAccessBundle, Task};
use crate::schema::{access_bundles, task_bundles, tasks};

#[tauri::command]
pub fn list_bundles(state: State<'_, AppState>) -> Result<Vec<AccessBundle>> {
    let mut conn = state.conn()?;
    Ok(access_bundles::table
        .order(access_bundles::name.asc())
        .select(AccessBundle::as_select())
        .load(&mut conn)?)
}

#[tauri::command]
pub fn create_bundle(state: State<'_, AppState>, bundle: NewAccessBundle) -> Result<AccessBundle> {
    if bundle.name.trim().is_empty() {
        return Err(Error::Invalid("bundle name is required".into()));
    }

    // The slug is what artifacts and AI replies refer to, so derive a stable
    // one from the name when the caller didn't supply it.
    let slug = bundle
        .slug
        .clone()
        .map(|s| slugify(&s))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| slugify(&bundle.name));
    if slug.is_empty() {
        return Err(Error::Invalid(
            "bundle name must contain at least one letter or digit".into(),
        ));
    }

    let mut conn = state.conn()?;
    diesel::insert_into(access_bundles::table)
        .values(NewAccessBundle {
            slug: Some(slug.clone()),
            ..bundle
        })
        .returning(AccessBundle::as_returning())
        .get_result(&mut conn)
        .map_err(|err| duplicate_slug(err, &slug))
}

#[tauri::command]
pub fn update_bundle(
    state: State<'_, AppState>,
    id: i32,
    patch: AccessBundlePatch,
) -> Result<AccessBundle> {
    let mut conn = state.conn()?;
    diesel::update(access_bundles::table.find(id))
        .set((&patch, access_bundles::updated_at.eq(now())))
        .returning(AccessBundle::as_returning())
        .get_result(&mut conn)
        .optional()?
        .ok_or_else(|| Error::NotFound(format!("bundle {id}")))
}

#[tauri::command]
pub fn delete_bundle(state: State<'_, AppState>, id: i32) -> Result<()> {
    let mut conn = state.conn()?;
    let deleted = diesel::delete(access_bundles::table.find(id)).execute(&mut conn)?;
    if deleted == 0 {
        return Err(Error::NotFound(format!("bundle {id}")));
    }
    Ok(())
}

/// Put a task in a bundle. Idempotent, so re-importing an AI reply that
/// repeats an assignment is harmless.
#[tauri::command]
pub fn assign_task_to_bundle(state: State<'_, AppState>, task_id: i32, bundle_id: i32) -> Result<()> {
    let mut conn = state.conn()?;
    assign(&mut conn, task_id, bundle_id)
}

pub fn assign(conn: &mut DbConn, task_id: i32, bundle_id: i32) -> Result<()> {
    diesel::insert_into(task_bundles::table)
        .values((
            task_bundles::task_id.eq(task_id),
            task_bundles::bundle_id.eq(bundle_id),
        ))
        .on_conflict_do_nothing()
        .execute(conn)?;
    Ok(())
}

#[tauri::command]
pub fn unassign_task_from_bundle(
    state: State<'_, AppState>,
    task_id: i32,
    bundle_id: i32,
) -> Result<()> {
    let mut conn = state.conn()?;
    diesel::delete(
        task_bundles::table
            .filter(task_bundles::task_id.eq(task_id))
            .filter(task_bundles::bundle_id.eq(bundle_id)),
    )
    .execute(&mut conn)?;
    Ok(())
}

/// A bundle with its open tasks, ranked, plus the totals that answer "is this
/// trip worth making".
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BundlePlan {
    pub bundle: AccessBundle,
    pub tasks: Vec<PlannedTask>,
    pub total_minutes: i32,
    pub total_diy_cents: i32,
    pub total_contractor_cents: i32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedTask {
    #[serde(flatten)]
    pub task: Task,
    pub minutes: Option<i32>,
    pub diy_cents: i32,
    pub contractor_cents: Option<i32>,
    pub materials_cents: i32,
    /// Ranking score; higher is more worth doing. See `artifact::TaskView::score`.
    pub score: f64,
}

impl From<TaskView> for PlannedTask {
    fn from(view: TaskView) -> Self {
        Self {
            minutes: view.minutes(),
            diy_cents: view.diy_cents(),
            contractor_cents: view.contractor_cents(),
            materials_cents: view.materials_cents(),
            score: view.score(),
            task: view.task,
        }
    }
}

/// Every bundle that still has open work, ordered by how much the trip buys
/// you, with each bundle's tasks ranked by impact against time and cost.
#[tauri::command]
pub fn bundle_plan(state: State<'_, AppState>) -> Result<Vec<BundlePlan>> {
    let mut conn = state.conn()?;
    let library = super::artifacts::load_library(&mut conn, false)?;

    let mut plans: Vec<BundlePlan> = library
        .bundles
        .into_iter()
        .filter(|view| view.tasks.iter().any(TaskView::is_open))
        .map(|mut view| {
            view.tasks.retain(TaskView::is_open);
            artifact::rank(&mut view.tasks);

            BundlePlan {
                // The access setup is part of what the trip costs.
                total_minutes: view.bundle.setup_minutes.unwrap_or(0)
                    + view.tasks.iter().filter_map(TaskView::minutes).sum::<i32>(),
                total_diy_cents: view.tasks.iter().map(TaskView::diy_cents).sum(),
                total_contractor_cents: view
                    .tasks
                    .iter()
                    .filter_map(TaskView::contractor_cents)
                    .sum(),
                tasks: view.tasks.into_iter().map(PlannedTask::from).collect(),
                bundle: view.bundle,
            }
        })
        .collect();

    // Best bundle first: the one whose tasks are collectively most worth doing.
    plans.sort_by(|a, b| {
        let total = |plan: &BundlePlan| plan.tasks.iter().map(|t| t.score).sum::<f64>();
        total(b)
            .partial_cmp(&total(a))
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    Ok(plans)
}

/// Open tasks that share nothing with anyone — nothing to batch them into yet.
#[tauri::command]
pub fn unbundled_tasks(state: State<'_, AppState>) -> Result<Vec<Task>> {
    let mut conn = state.conn()?;
    let bundled = task_bundles::table.select(task_bundles::task_id);

    Ok(tasks::table
        .filter(tasks::id.ne_all(bundled))
        .filter(tasks::status.ne_all(vec!["done", "skipped"]))
        .order((tasks::priority.desc(), tasks::title.asc()))
        .select(Task::as_select())
        .load(&mut conn)?)
}

/// SQLite reports a UNIQUE violation without naming the column; turn it into a
/// message that says what to do about it.
fn duplicate_slug(err: diesel::result::Error, slug: &str) -> Error {
    use diesel::result::{DatabaseErrorKind, Error as DieselError};

    match err {
        DieselError::DatabaseError(DatabaseErrorKind::UniqueViolation, _) => Error::Invalid(
            format!("a bundle with the slug '{slug}' already exists — rename it or reuse that one"),
        ),
        other => Error::Database(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::test_pool;
    use crate::models::NewTask;

    fn bundle(conn: &mut DbConn, name: &str, setup_minutes: Option<i32>) -> AccessBundle {
        diesel::insert_into(access_bundles::table)
            .values(NewAccessBundle {
                slug: Some(slugify(name)),
                name: name.into(),
                setup_minutes,
                ..Default::default()
            })
            .returning(AccessBundle::as_returning())
            .get_result(conn)
            .unwrap()
    }

    fn task(conn: &mut DbConn, title: &str, impact: i32, minutes: i32) -> Task {
        diesel::insert_into(tasks::table)
            .values(NewTask {
                title: title.into(),
                impact: Some(impact),
                diy_minutes: Some(minutes),
                diy_cost_cents: Some(0),
                ..Default::default()
            })
            .returning(Task::as_returning())
            .get_result(conn)
            .unwrap()
    }

    #[test]
    fn assigning_a_task_twice_is_not_an_error() {
        let pool = test_pool();
        let mut conn = pool.get().unwrap();
        let bundle = bundle(&mut conn, "Attic access", None);
        let task = task(&mut conn, "Add insulation", 4, 240);

        assign(&mut conn, task.id, bundle.id).unwrap();
        assign(&mut conn, task.id, bundle.id).unwrap();

        let count: i64 = task_bundles::table
            .filter(task_bundles::bundle_id.eq(bundle.id))
            .count()
            .get_result(&mut conn)
            .unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn a_task_can_live_in_several_bundles() {
        let pool = test_pool();
        let mut conn = pool.get().unwrap();
        let ceiling = bundle(&mut conn, "Hall bath ceiling open", Some(45));
        let attic = bundle(&mut conn, "Attic access", Some(20));
        let task = task(&mut conn, "Replace exhaust fan", 4, 180);

        assign(&mut conn, task.id, ceiling.id).unwrap();
        assign(&mut conn, task.id, attic.id).unwrap();

        let count: i64 = task_bundles::table
            .filter(task_bundles::task_id.eq(task.id))
            .count()
            .get_result(&mut conn)
            .unwrap();
        assert_eq!(count, 2);
    }

    #[test]
    fn deleting_a_bundle_leaves_its_tasks_alone() {
        let pool = test_pool();
        let mut conn = pool.get().unwrap();
        let bundle = bundle(&mut conn, "Water main off", Some(15));
        let task = task(&mut conn, "Swap the kitchen shutoffs", 3, 90);
        assign(&mut conn, task.id, bundle.id).unwrap();

        diesel::delete(access_bundles::table.find(bundle.id))
            .execute(&mut conn)
            .unwrap();

        assert_eq!(
            tasks::table.count().get_result::<i64>(&mut conn).unwrap(),
            1,
            "the task should outlive the bundle"
        );
        assert_eq!(
            task_bundles::table
                .count()
                .get_result::<i64>(&mut conn)
                .unwrap(),
            0,
            "the membership row should be cascaded away"
        );
    }
}
