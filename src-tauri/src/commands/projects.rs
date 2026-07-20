use diesel::prelude::*;
use tauri::State;

use super::{now, AppState};
use crate::error::{Error, Result};
use crate::models::{NewProject, Project};
use crate::schema::projects;

#[tauri::command]
pub fn list_projects(state: State<'_, AppState>, status: Option<String>) -> Result<Vec<Project>> {
    let mut conn = state.conn()?;
    let mut q = projects::table.into_boxed();

    if let Some(status) = status {
        q = q.filter(projects::status.eq(status));
    }

    Ok(q.order((projects::priority.desc(), projects::due_date.asc()))
        .select(Project::as_select())
        .load(&mut conn)?)
}

#[tauri::command]
pub fn create_project(state: State<'_, AppState>, project: NewProject) -> Result<Project> {
    if project.name.trim().is_empty() {
        return Err(Error::Invalid("project name is required".into()));
    }
    let mut conn = state.conn()?;
    Ok(diesel::insert_into(projects::table)
        .values(&project)
        .returning(Project::as_returning())
        .get_result(&mut conn)?)
}

#[tauri::command]
pub fn set_project_status(state: State<'_, AppState>, id: i32, status: String) -> Result<Project> {
    const ALLOWED: [&str; 5] = ["planned", "active", "blocked", "done", "abandoned"];
    if !ALLOWED.contains(&status.as_str()) {
        return Err(Error::Invalid(format!(
            "unknown project status '{status}' (expected one of {})",
            ALLOWED.join(", ")
        )));
    }

    let mut conn = state.conn()?;
    diesel::update(projects::table.find(id))
        .set((projects::status.eq(status), projects::updated_at.eq(now())))
        .returning(Project::as_returning())
        .get_result(&mut conn)
        .optional()?
        .ok_or_else(|| Error::NotFound(format!("project {id}")))
}

#[tauri::command]
pub fn delete_project(state: State<'_, AppState>, id: i32) -> Result<()> {
    let mut conn = state.conn()?;
    let deleted = diesel::delete(projects::table.find(id)).execute(&mut conn)?;
    if deleted == 0 {
        return Err(Error::NotFound(format!("project {id}")));
    }
    Ok(())
}
