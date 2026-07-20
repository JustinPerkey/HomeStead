use diesel::prelude::*;
use tauri::State;

use super::{now, AppState};
use crate::error::{Error, Result};
use crate::models::{NewTool, Tool, ToolPatch};
use crate::schema::tools;

/// List tools, newest first. `query` does a case-insensitive substring match
/// across name, brand, model number, and category — enough to answer
/// "do I already own a 7/16 deep socket?" before buying another.
#[tauri::command]
pub fn list_tools(state: State<'_, AppState>, query: Option<String>) -> Result<Vec<Tool>> {
    let mut conn = state.conn()?;
    let mut q = tools::table.into_boxed();

    if let Some(term) = query.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
        let pattern = format!("%{term}%");
        q = q.filter(
            tools::name
                .like(pattern.clone())
                .or(tools::brand.like(pattern.clone()))
                .or(tools::model_number.like(pattern.clone()))
                .or(tools::category.like(pattern)),
        );
    }

    Ok(q.order(tools::created_at.desc())
        .select(Tool::as_select())
        .load(&mut conn)?)
}

#[tauri::command]
pub fn get_tool(state: State<'_, AppState>, id: i32) -> Result<Tool> {
    let mut conn = state.conn()?;
    tools::table
        .find(id)
        .select(Tool::as_select())
        .first(&mut conn)
        .optional()?
        .ok_or_else(|| Error::NotFound(format!("tool {id}")))
}

#[tauri::command]
pub fn create_tool(state: State<'_, AppState>, tool: NewTool) -> Result<Tool> {
    if tool.name.trim().is_empty() {
        return Err(Error::Invalid("tool name is required".into()));
    }
    let mut conn = state.conn()?;
    Ok(diesel::insert_into(tools::table)
        .values(&tool)
        .returning(Tool::as_returning())
        .get_result(&mut conn)?)
}

#[tauri::command]
pub fn update_tool(state: State<'_, AppState>, id: i32, patch: ToolPatch) -> Result<Tool> {
    let mut conn = state.conn()?;
    diesel::update(tools::table.find(id))
        .set((&patch, tools::updated_at.eq(now())))
        .returning(Tool::as_returning())
        .get_result(&mut conn)
        .optional()?
        .ok_or_else(|| Error::NotFound(format!("tool {id}")))
}

#[tauri::command]
pub fn delete_tool(state: State<'_, AppState>, id: i32) -> Result<()> {
    let mut conn = state.conn()?;
    let deleted = diesel::delete(tools::table.find(id)).execute(&mut conn)?;
    if deleted == 0 {
        return Err(Error::NotFound(format!("tool {id}")));
    }
    Ok(())
}
