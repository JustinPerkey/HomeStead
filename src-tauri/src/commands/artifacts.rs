//! Artifacts and the AI round-trip.
//!
//! * `export_artifacts` writes `HOMESTEAD.md` plus one file per project.
//! * `build_prompt` produces text to paste into any chat window.
//! * `preview_import` / `apply_import` read the reply back in — preview first,
//!   so nothing is written until the user has seen what would change.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use diesel::prelude::*;
use serde::Serialize;
use tauri::{Manager, State};

use super::{now, AppState};
use crate::artifact::{self, BundleView, Library, ProjectView, TaskView};
use crate::db::DbConn;
use crate::error::{Error, Result};
use crate::interchange::{self, ParsedBundle, ParsedTask};
use crate::models::{
    AccessBundle, Material, NewAccessBundle, NewMaterial, NewProject, NewStep, NewTask, Project,
    Step, Task, TaskPatch, Tool,
};
use crate::prompt::{self, PromptGoal};
use crate::schema::{access_bundles, materials, projects, steps, task_bundles, tasks, tools};

// --------------------------------------------------------------- loading

/// Load everything the renderers need in a fixed number of queries, rather
/// than one per task.
pub fn load_library(conn: &mut DbConn, include_done: bool) -> Result<Library> {
    let all_projects: Vec<Project> = projects::table
        .order((projects::priority.desc(), projects::name.asc()))
        .select(Project::as_select())
        .load(conn)?;

    let mut task_query = tasks::table.into_boxed();
    if !include_done {
        task_query = task_query.filter(tasks::status.ne_all(vec!["done", "skipped"]));
    }
    let all_tasks: Vec<Task> = task_query
        .order((tasks::position.asc(), tasks::id.asc()))
        .select(Task::as_select())
        .load(conn)?;

    let task_ids: Vec<i32> = all_tasks.iter().map(|t| t.id).collect();

    let mut materials_by_task: HashMap<i32, Vec<Material>> = HashMap::new();
    for material in materials::table
        .filter(materials::task_id.eq_any(&task_ids))
        .order((materials::position.asc(), materials::id.asc()))
        .select(Material::as_select())
        .load::<Material>(conn)?
    {
        if let Some(task_id) = material.task_id {
            materials_by_task.entry(task_id).or_default().push(material);
        }
    }

    let mut steps_by_task: HashMap<i32, Vec<Step>> = HashMap::new();
    for step in steps::table
        .filter(steps::task_id.eq_any(&task_ids))
        .order((steps::position.asc(), steps::id.asc()))
        .select(Step::as_select())
        .load::<Step>(conn)?
    {
        steps_by_task.entry(step.task_id).or_default().push(step);
    }

    let all_bundles: Vec<AccessBundle> = access_bundles::table
        .order(access_bundles::name.asc())
        .select(AccessBundle::as_select())
        .load(conn)?;

    let memberships: Vec<(i32, i32)> = task_bundles::table
        .select((task_bundles::task_id, task_bundles::bundle_id))
        .load(conn)?;

    let slug_by_id: HashMap<i32, &str> = all_bundles
        .iter()
        .map(|b| (b.id, b.slug.as_str()))
        .collect();
    let mut slugs_by_task: HashMap<i32, Vec<String>> = HashMap::new();
    for (task_id, bundle_id) in &memberships {
        if let Some(slug) = slug_by_id.get(bundle_id) {
            slugs_by_task
                .entry(*task_id)
                .or_default()
                .push((*slug).to_string());
        }
    }

    let views: Vec<TaskView> = all_tasks
        .into_iter()
        .map(|task| TaskView {
            materials: materials_by_task.remove_or_default(task.id),
            steps: steps_by_task.remove_or_default(task.id),
            bundles: slugs_by_task.remove_or_default(task.id),
            task,
        })
        .collect();

    // Views are consumed by both the project grouping and the bundle grouping,
    // so bundles get clones and the projects keep the originals.
    let bundles = all_bundles
        .into_iter()
        .map(|bundle| {
            let members: Vec<TaskView> = memberships
                .iter()
                .filter(|(_, bundle_id)| *bundle_id == bundle.id)
                .filter_map(|(task_id, _)| views.iter().find(|v| v.task.id == *task_id))
                .cloned()
                .collect();
            BundleView {
                bundle,
                tasks: members,
            }
        })
        .collect();

    let mut by_project: HashMap<i32, Vec<TaskView>> = HashMap::new();
    let mut loose_tasks = Vec::new();
    for view in views {
        match view.task.project_id {
            Some(project_id) => by_project.entry(project_id).or_default().push(view),
            None => loose_tasks.push(view),
        }
    }

    let mut projects: Vec<ProjectView> = all_projects
        .into_iter()
        .map(|project| {
            let mut tasks = by_project.remove(&project.id).unwrap_or_default();
            artifact::rank(&mut tasks);
            ProjectView { project, tasks }
        })
        .collect();
    projects.retain(|view| !view.tasks.is_empty() || view.project.status != "done");
    artifact::rank(&mut loose_tasks);

    let owned_tools: HashSet<String> = tools::table
        .select(tools::name)
        .load::<String>(conn)?
        .into_iter()
        .map(|name| name.trim().to_lowercase())
        .collect();

    Ok(Library {
        projects,
        loose_tasks,
        bundles,
        owned_tools,
        generated_on: Some(chrono::Utc::now().date_naive()),
    })
}

/// `HashMap::remove` with an empty fallback, to keep the view construction
/// above readable.
trait RemoveOrDefault<V> {
    fn remove_or_default(&mut self, key: i32) -> V;
}

impl<V: Default> RemoveOrDefault<V> for HashMap<i32, V> {
    fn remove_or_default(&mut self, key: i32) -> V {
        self.remove(&key).unwrap_or_default()
    }
}

// --------------------------------------------------------------- export

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub directory: String,
    pub master_path: String,
    pub project_paths: Vec<String>,
}

/// Write the artifacts to `directory`, defaulting to `artifacts/` inside the
/// app data directory. Existing files are overwritten: the database is the
/// source of truth and these files are a rendering of it.
#[tauri::command]
pub fn export_artifacts(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    directory: Option<String>,
    include_done: Option<bool>,
) -> Result<ExportResult> {
    let root = match directory.as_deref().map(str::trim).filter(|d| !d.is_empty()) {
        Some(directory) => PathBuf::from(directory),
        None => app.path().app_data_dir()?.join("artifacts"),
    };

    let mut conn = state.conn()?;
    let library = load_library(&mut conn, include_done.unwrap_or(true))?;

    let projects_dir = root.join("projects");
    std::fs::create_dir_all(&projects_dir)?;

    let master_path = root.join("HOMESTEAD.md");
    write_if_changed(&master_path, &artifact::render_master(&library))?;

    let mut project_paths = Vec::new();
    for view in &library.projects {
        let path = projects_dir.join(format!("{}.md", artifact::project_slug(&view.project)));
        write_if_changed(&path, &artifact::render_project(view, &library.owned_tools))?;
        project_paths.push(path.to_string_lossy().into_owned());
    }

    Ok(ExportResult {
        directory: root.to_string_lossy().into_owned(),
        master_path: master_path.to_string_lossy().into_owned(),
        project_paths,
    })
}

/// Render the artifacts without touching the disk — for a preview pane, or to
/// copy straight to the clipboard.
#[tauri::command]
pub fn render_artifacts(
    state: State<'_, AppState>,
    include_done: Option<bool>,
) -> Result<HashMap<String, String>> {
    let mut conn = state.conn()?;
    let library = load_library(&mut conn, include_done.unwrap_or(true))?;

    let mut rendered = HashMap::new();
    rendered.insert("HOMESTEAD.md".to_string(), artifact::render_master(&library));
    for view in &library.projects {
        rendered.insert(
            format!("projects/{}.md", artifact::project_slug(&view.project)),
            artifact::render_project(view, &library.owned_tools),
        );
    }
    Ok(rendered)
}

/// Skip the write when nothing changed, so exporting into a git repo doesn't
/// churn timestamps on files with identical contents.
fn write_if_changed(path: &Path, contents: &str) -> Result<()> {
    if std::fs::read_to_string(path).is_ok_and(|existing| existing == contents) {
        return Ok(());
    }
    std::fs::write(path, contents)?;
    Ok(())
}

// --------------------------------------------------------------- prompt

/// Build the paste-into-any-AI prompt. With no `task_ids`, every open task is
/// included.
#[tauri::command]
pub fn build_prompt(
    state: State<'_, AppState>,
    goal: PromptGoal,
    task_ids: Option<Vec<i32>>,
    context: Option<String>,
) -> Result<String> {
    let mut conn = state.conn()?;
    let library = load_library(&mut conn, false)?;

    let selected: Vec<TaskView> = match task_ids {
        Some(ids) if !ids.is_empty() => library
            .all_tasks()
            .filter(|view| ids.contains(&view.task.id))
            .cloned()
            .collect(),
        _ => library.all_tasks().cloned().collect(),
    };

    let bundles: Vec<AccessBundle> = library
        .bundles
        .iter()
        .map(|view| view.bundle.clone())
        .collect();

    // The whole library, not just what the selected tasks reference: the point
    // is to stop the AI recommending a purchase that's already in the garage.
    let owned: Vec<Tool> = tools::table
        .order(tools::name.asc())
        .select(Tool::as_select())
        .load(&mut conn)?;

    prompt::build(goal, &selected, &bundles, &owned, context.as_deref())
}

// --------------------------------------------------------------- import

/// What an import would do, in the user's words rather than row counts.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreview {
    pub changes: Vec<ImportChange>,
    /// Blocks that could not be read, and why.
    pub warnings: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportChange {
    /// `createTask` | `updateTask` | `createBundle` | `updateBundle`
    pub action: String,
    pub title: String,
    /// Human-readable list of what changes, e.g. "3 materials, 7 steps".
    pub details: Vec<String>,
}

/// Parse a pasted reply and report what it would change, without writing.
#[tauri::command]
pub fn preview_import(state: State<'_, AppState>, text: String) -> Result<ImportPreview> {
    let document = interchange::parse_document(&text)?;
    let mut conn = state.conn()?;

    let mut preview = ImportPreview {
        warnings: document.warnings,
        ..Default::default()
    };

    for bundle in &document.bundles {
        let exists = find_bundle(&mut conn, &bundle.slug)?.is_some();
        preview.changes.push(ImportChange {
            action: if exists { "updateBundle" } else { "createBundle" }.into(),
            title: bundle.name.clone(),
            details: vec![format!("slug `{}`", bundle.slug)],
        });
    }

    for task in &document.tasks {
        let existing = resolve_task(&mut conn, task)?;
        preview.changes.push(ImportChange {
            action: if existing.is_some() { "updateTask" } else { "createTask" }.into(),
            title: task.title.clone(),
            details: describe(task),
        });
    }

    Ok(preview)
}

fn describe(task: &ParsedTask) -> Vec<String> {
    let mut details = Vec::new();
    if let Some(minutes) = task.diy_minutes {
        details.push(format!("time {}", artifact::duration(minutes)));
    }
    if let Some(cents) = task.diy_cost_cents {
        details.push(format!("DIY {}", artifact::money(cents)));
    }
    if let Some(low) = task.contractor_cost_low_cents {
        let high = task.contractor_cost_high_cents.unwrap_or(low);
        details.push(format!(
            "contractor {}–{}",
            artifact::money(low),
            artifact::money(high)
        ));
    }
    if let Some(skill) = task.skill_level {
        details.push(format!("skill {skill}"));
    }
    if let Some(impact) = task.impact {
        details.push(format!("impact {impact}"));
    }
    if !task.materials.is_empty() {
        details.push(format!("{} materials", task.materials.len()));
    }
    if !task.steps.is_empty() {
        details.push(format!("{} steps", task.steps.len()));
    }
    if !task.bundles.is_empty() {
        details.push(format!("bundles: {}", task.bundles.join(", ")));
    }
    details
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub tasks_created: usize,
    pub tasks_updated: usize,
    pub bundles_created: usize,
    pub materials_written: usize,
    pub steps_written: usize,
    pub warnings: Vec<String>,
}

/// Write a parsed reply. All of it lands or none of it does, so a bad block
/// halfway down can't leave the library half-updated.
#[tauri::command]
pub fn apply_import(state: State<'_, AppState>, text: String) -> Result<ImportResult> {
    let document = interchange::parse_document(&text)?;
    let mut conn = state.conn()?;

    conn.transaction::<ImportResult, Error, _>(|conn| {
        let mut result = ImportResult {
            warnings: document.warnings.clone(),
            ..Default::default()
        };

        for parsed in &document.bundles {
            if upsert_bundle(conn, parsed)? {
                result.bundles_created += 1;
            }
        }

        for parsed in &document.tasks {
            let task = match resolve_task(conn, parsed)? {
                Some(existing) => {
                    apply_patch(conn, existing.id, parsed)?;
                    result.tasks_updated += 1;
                    existing
                }
                None => {
                    result.tasks_created += 1;
                    insert_task(conn, parsed)?
                }
            };

            // Materials and steps are replaced wholesale when the reply
            // includes them: an AI returns the complete list, and merging
            // line-by-line would silently duplicate everything.
            if !parsed.materials.is_empty() {
                result.materials_written += replace_materials(conn, task.id, parsed)?;
            }
            if !parsed.steps.is_empty() {
                result.steps_written += replace_steps(conn, task.id, parsed)?;
            }

            for slug in &parsed.bundles {
                let bundle = ensure_bundle(conn, slug)?;
                super::bundles::assign(conn, task.id, bundle.id)?;
            }
        }

        Ok(result)
    })
}

/// Match on id first; fall back to an exact title match within the same
/// project, because an AI asked to invent tasks often re-sends one it was
/// already given without the id.
fn resolve_task(conn: &mut DbConn, parsed: &ParsedTask) -> Result<Option<Task>> {
    if let Some(id) = parsed.id {
        if let Some(task) = tasks::table
            .find(id)
            .select(Task::as_select())
            .first(conn)
            .optional()?
        {
            return Ok(Some(task));
        }
    }

    let project_id = match &parsed.project {
        Some(name) => find_project(conn, name)?.map(|p| p.id),
        None => None,
    };

    let mut q = tasks::table.into_boxed().filter(tasks::title.eq(&parsed.title));
    q = match project_id {
        Some(project_id) => q.filter(tasks::project_id.eq(project_id)),
        None => q.filter(tasks::project_id.is_null()),
    };

    Ok(q.select(Task::as_select()).first(conn).optional()?)
}

fn find_project(conn: &mut DbConn, name: &str) -> Result<Option<Project>> {
    Ok(projects::table
        .filter(projects::name.eq(name))
        .select(Project::as_select())
        .first(conn)
        .optional()?)
}

fn find_bundle(conn: &mut DbConn, slug: &str) -> Result<Option<AccessBundle>> {
    Ok(access_bundles::table
        .filter(access_bundles::slug.eq(slug))
        .select(AccessBundle::as_select())
        .first(conn)
        .optional()?)
}

/// Returns true when a new bundle was created.
fn upsert_bundle(conn: &mut DbConn, parsed: &ParsedBundle) -> Result<bool> {
    if let Some(existing) = find_bundle(conn, &parsed.slug)? {
        diesel::update(access_bundles::table.find(existing.id))
            .set((
                access_bundles::name.eq(&parsed.name),
                access_bundles::description.eq(parsed.description.as_ref().or(existing.description.as_ref())),
                access_bundles::room.eq(parsed.room.as_ref().or(existing.room.as_ref())),
                access_bundles::preconditions
                    .eq(parsed.preconditions.as_ref().or(existing.preconditions.as_ref())),
                access_bundles::setup_minutes.eq(parsed.setup_minutes.or(existing.setup_minutes)),
                access_bundles::updated_at.eq(now()),
            ))
            .execute(conn)?;
        return Ok(false);
    }

    diesel::insert_into(access_bundles::table)
        .values(NewAccessBundle {
            slug: Some(parsed.slug.clone()),
            name: parsed.name.clone(),
            description: parsed.description.clone(),
            room: parsed.room.clone(),
            preconditions: parsed.preconditions.clone(),
            setup_minutes: parsed.setup_minutes,
        })
        .execute(conn)?;
    Ok(true)
}

/// A task can name a bundle the library has never heard of. Create a stub
/// rather than dropping the grouping on the floor — the name can be fixed
/// later, but the relationship is the hard part to reconstruct.
fn ensure_bundle(conn: &mut DbConn, slug: &str) -> Result<AccessBundle> {
    if let Some(existing) = find_bundle(conn, slug)? {
        return Ok(existing);
    }

    Ok(diesel::insert_into(access_bundles::table)
        .values(NewAccessBundle {
            slug: Some(slug.to_string()),
            name: title_case(slug),
            ..Default::default()
        })
        .returning(AccessBundle::as_returning())
        .get_result(conn)?)
}

/// `hall-bath-ceiling-open` -> `Hall bath ceiling open`.
fn title_case(slug: &str) -> String {
    let spaced = slug.replace('-', " ");
    let mut chars = spaced.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => spaced,
    }
}

fn insert_task(conn: &mut DbConn, parsed: &ParsedTask) -> Result<Task> {
    let project_id = match &parsed.project {
        Some(name) if !name.trim().is_empty() => Some(ensure_project(conn, name)?.id),
        _ => None,
    };

    Ok(diesel::insert_into(tasks::table)
        .values(NewTask {
            project_id,
            parent_task_id: None,
            title: parsed.title.clone(),
            notes: parsed.notes.clone(),
            room: parsed.room.clone(),
            season: parsed.season.clone(),
            due_date: None,
            estimated_cost_cents: parsed.diy_cost_cents,
            skill_level: parsed.skill_level,
            impact: parsed.impact,
            diy_minutes: parsed.diy_minutes,
            diy_cost_cents: parsed.diy_cost_cents,
            contractor_cost_low_cents: parsed.contractor_cost_low_cents,
            contractor_cost_high_cents: parsed.contractor_cost_high_cents,
            permit_required: parsed.permit_required,
        })
        .returning(Task::as_returning())
        .get_result(conn)?)
}

fn ensure_project(conn: &mut DbConn, name: &str) -> Result<Project> {
    if let Some(existing) = find_project(conn, name)? {
        return Ok(existing);
    }

    Ok(diesel::insert_into(projects::table)
        .values(NewProject {
            name: name.to_string(),
            ..Default::default()
        })
        .returning(Project::as_returning())
        .get_result(conn)?)
}

/// Only fields the reply actually filled in are written. An AI that omits
/// `impact` must not erase the value already on the row.
fn apply_patch(conn: &mut DbConn, id: i32, parsed: &ParsedTask) -> Result<()> {
    let patch = TaskPatch {
        title: Some(parsed.title.clone()),
        notes: parsed.notes.clone(),
        room: parsed.room.clone(),
        status: parsed.status.clone(),
        priority: parsed.priority,
        season: parsed.season.clone(),
        skill_level: parsed.skill_level,
        impact: parsed.impact,
        diy_minutes: parsed.diy_minutes,
        diy_cost_cents: parsed.diy_cost_cents,
        contractor_cost_low_cents: parsed.contractor_cost_low_cents,
        contractor_cost_high_cents: parsed.contractor_cost_high_cents,
        permit_required: parsed.permit_required,
        ..Default::default()
    };

    diesel::update(tasks::table.find(id))
        .set((&patch, tasks::updated_at.eq(now())))
        .execute(conn)?;
    Ok(())
}

fn replace_materials(conn: &mut DbConn, task_id: i32, parsed: &ParsedTask) -> Result<usize> {
    diesel::delete(materials::table.filter(materials::task_id.eq(task_id))).execute(conn)?;

    let rows: Vec<NewMaterial> = parsed
        .materials
        .iter()
        .enumerate()
        .map(|(index, material)| NewMaterial {
            task_id: Some(task_id),
            name: material.name.clone(),
            spec: material.spec.clone(),
            quantity: Some(material.quantity),
            unit: Some(material.unit.clone()),
            unit_cost_cents: material.unit_cost_cents,
            vendor: material.vendor.clone(),
            on_hand: Some(material.on_hand),
            position: Some(index as i32),
            ..Default::default()
        })
        .collect();

    Ok(diesel::insert_into(materials::table)
        .values(&rows)
        .execute(conn)?)
}

fn replace_steps(conn: &mut DbConn, task_id: i32, parsed: &ParsedTask) -> Result<usize> {
    diesel::delete(steps::table.filter(steps::task_id.eq(task_id))).execute(conn)?;

    let rows: Vec<NewStep> = parsed
        .steps
        .iter()
        .enumerate()
        .map(|(index, step)| NewStep {
            task_id,
            position: Some(index as i32),
            instruction: step.instruction.clone(),
            minutes: step.minutes,
            skill_level: step.skill_level,
            warning: step.warning.clone(),
        })
        .collect();

    Ok(diesel::insert_into(steps::table).values(&rows).execute(conn)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::test_pool;

    const REPLY: &str = r#"
```homestead
---
type: bundle
slug: hall-bath-ceiling-open
name: Hall bath ceiling open
preconditions: breaker off at panel
setup: 45m
---
```

```homestead
---
type: task
project: Hall Bath Refresh
title: Replace exhaust fan
bundles: hall-bath-ceiling-open
skill: 3
impact: 4
diy_minutes: 3h
diy_cost: $145.00
contractor_cost: $450 - $700
---

## Materials
- Panasonic FV-0511VQ1 | 1 each | $118.00 | Home Depot
- 4 in duct clamp | 2 each | $3.25

## Steps
1. (10m, skill 1) Kill the breaker. !! Verify dead first.
2. (45m, skill 3) Drop the old housing.
```
"#;

    fn apply(conn: &mut DbConn, text: &str) -> ImportResult {
        let document = interchange::parse_document(text).unwrap();
        let mut result = ImportResult::default();

        for parsed in &document.bundles {
            if upsert_bundle(conn, parsed).unwrap() {
                result.bundles_created += 1;
            }
        }
        for parsed in &document.tasks {
            let task = match resolve_task(conn, parsed).unwrap() {
                Some(existing) => {
                    apply_patch(conn, existing.id, parsed).unwrap();
                    result.tasks_updated += 1;
                    existing
                }
                None => {
                    result.tasks_created += 1;
                    insert_task(conn, parsed).unwrap()
                }
            };
            if !parsed.materials.is_empty() {
                result.materials_written += replace_materials(conn, task.id, parsed).unwrap();
            }
            if !parsed.steps.is_empty() {
                result.steps_written += replace_steps(conn, task.id, parsed).unwrap();
            }
            for slug in &parsed.bundles {
                let bundle = ensure_bundle(conn, slug).unwrap();
                super::super::bundles::assign(conn, task.id, bundle.id).unwrap();
            }
        }
        result
    }

    #[test]
    fn importing_a_reply_creates_the_whole_shape() {
        let pool = test_pool();
        let mut conn = pool.get().unwrap();

        let result = apply(&mut conn, REPLY);

        assert_eq!(result.bundles_created, 1);
        assert_eq!(result.tasks_created, 1);
        assert_eq!(result.materials_written, 2);
        assert_eq!(result.steps_written, 2);

        let task: Task = tasks::table
            .select(Task::as_select())
            .first(&mut conn)
            .unwrap();
        assert_eq!(task.diy_minutes, Some(180));
        assert_eq!(task.contractor_cost_low_cents, Some(45_000));
        assert_eq!(task.contractor_cost_high_cents, Some(70_000));
        assert!(
            task.project_id.is_some(),
            "the named project should have been created"
        );
    }

    #[test]
    fn importing_the_same_reply_twice_does_not_duplicate() {
        let pool = test_pool();
        let mut conn = pool.get().unwrap();

        apply(&mut conn, REPLY);
        let second = apply(&mut conn, REPLY);

        assert_eq!(second.tasks_created, 0, "the task should be matched by title");
        assert_eq!(second.tasks_updated, 1);
        assert_eq!(tasks::table.count().get_result::<i64>(&mut conn).unwrap(), 1);
        assert_eq!(
            materials::table.count().get_result::<i64>(&mut conn).unwrap(),
            2,
            "materials are replaced, not appended"
        );
        assert_eq!(
            task_bundles::table
                .count()
                .get_result::<i64>(&mut conn)
                .unwrap(),
            1
        );
    }

    #[test]
    fn an_import_that_omits_a_field_does_not_erase_it() {
        let pool = test_pool();
        let mut conn = pool.get().unwrap();
        apply(&mut conn, REPLY);

        // A follow-up reply about steps only, with no estimates in it.
        apply(
            &mut conn,
            "```homestead\n---\ntype: task\nproject: Hall Bath Refresh\n\
             title: Replace exhaust fan\n---\n\n## Steps\n1. Only step.\n```",
        );

        let task: Task = tasks::table
            .select(Task::as_select())
            .first(&mut conn)
            .unwrap();
        assert_eq!(task.impact, Some(4), "impact should have survived");
        assert_eq!(task.diy_minutes, Some(180));
        assert_eq!(
            steps::table.count().get_result::<i64>(&mut conn).unwrap(),
            1,
            "steps should have been replaced"
        );
    }

    #[test]
    fn an_unknown_bundle_slug_becomes_a_stub_instead_of_being_dropped() {
        let pool = test_pool();
        let mut conn = pool.get().unwrap();

        apply(
            &mut conn,
            "```homestead\n---\ntype: task\ntitle: Reseal the deck\n\
             bundles: deck-cleared\n---\n```",
        );

        let bundle: AccessBundle = access_bundles::table
            .select(AccessBundle::as_select())
            .first(&mut conn)
            .unwrap();
        assert_eq!(bundle.slug, "deck-cleared");
        assert_eq!(bundle.name, "Deck cleared");
    }

    #[test]
    fn the_library_loads_tasks_with_their_materials_steps_and_bundles() {
        let pool = test_pool();
        let mut conn = pool.get().unwrap();
        apply(&mut conn, REPLY);

        let library = load_library(&mut conn, false).unwrap();

        assert_eq!(library.projects.len(), 1);
        let view = &library.projects[0].tasks[0];
        assert_eq!(view.materials.len(), 2);
        assert_eq!(view.steps.len(), 2);
        assert_eq!(view.bundles, vec!["hall-bath-ceiling-open"]);
        assert_eq!(library.bundles[0].tasks.len(), 1);

        // And the whole thing renders.
        let markdown = artifact::render_master(&library);
        assert!(markdown.contains("Replace exhaust fan"));
        assert!(markdown.contains("While the hood is up"));
    }

    #[test]
    fn done_tasks_are_excluded_when_asked() {
        let pool = test_pool();
        let mut conn = pool.get().unwrap();
        apply(&mut conn, REPLY);

        diesel::update(tasks::table)
            .set(tasks::status.eq("done"))
            .execute(&mut conn)
            .unwrap();

        let open = load_library(&mut conn, false).unwrap();
        assert_eq!(open.all_tasks().count(), 0);

        let all = load_library(&mut conn, true).unwrap();
        assert_eq!(all.all_tasks().count(), 1);
    }
}
