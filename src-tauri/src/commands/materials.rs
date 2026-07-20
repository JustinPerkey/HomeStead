//! The planned bill of materials. `parts` records what was actually ordered;
//! these rows are what the estimates are built from.

use diesel::prelude::*;
use tauri::State;

use super::{now, AppState};
use crate::artifact::money;
use crate::error::{Error, Result};
use crate::models::{Material, MaterialPatch, NewMaterial};
use crate::schema::materials;

#[tauri::command]
pub fn list_materials(
    state: State<'_, AppState>,
    task_id: Option<i32>,
    project_id: Option<i32>,
) -> Result<Vec<Material>> {
    let mut conn = state.conn()?;
    let mut q = materials::table.into_boxed();

    if let Some(task_id) = task_id {
        q = q.filter(materials::task_id.eq(task_id));
    }
    if let Some(project_id) = project_id {
        q = q.filter(materials::project_id.eq(project_id));
    }

    Ok(q.order((materials::position.asc(), materials::id.asc()))
        .select(Material::as_select())
        .load(&mut conn)?)
}

#[tauri::command]
pub fn create_material(state: State<'_, AppState>, material: NewMaterial) -> Result<Material> {
    if material.name.trim().is_empty() {
        return Err(Error::Invalid("material name is required".into()));
    }
    if material.task_id.is_none() && material.project_id.is_none() {
        return Err(Error::Invalid(
            "a material must belong to a task or a project".into(),
        ));
    }
    if material.quantity.is_some_and(|q| q <= 0.0) {
        return Err(Error::Invalid("quantity must be greater than zero".into()));
    }

    let mut conn = state.conn()?;
    Ok(diesel::insert_into(materials::table)
        .values(&material)
        .returning(Material::as_returning())
        .get_result(&mut conn)?)
}

#[tauri::command]
pub fn update_material(
    state: State<'_, AppState>,
    id: i32,
    patch: MaterialPatch,
) -> Result<Material> {
    if patch.quantity.is_some_and(|q| q <= 0.0) {
        return Err(Error::Invalid("quantity must be greater than zero".into()));
    }

    let mut conn = state.conn()?;
    diesel::update(materials::table.find(id))
        .set((&patch, materials::updated_at.eq(now())))
        .returning(Material::as_returning())
        .get_result(&mut conn)
        .optional()?
        .ok_or_else(|| Error::NotFound(format!("material {id}")))
}

#[tauri::command]
pub fn delete_material(state: State<'_, AppState>, id: i32) -> Result<()> {
    let mut conn = state.conn()?;
    let deleted = diesel::delete(materials::table.find(id)).execute(&mut conn)?;
    if deleted == 0 {
        return Err(Error::NotFound(format!("material {id}")));
    }
    Ok(())
}

/// One shopping list for a whole project, with identical items merged so you
/// don't buy three separate tubes of the same sealant.
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShoppingLine {
    pub name: String,
    pub unit: String,
    pub quantity: f64,
    pub unit_cost_cents: Option<i32>,
    pub total_cents: i32,
    pub vendor: Option<String>,
    pub on_hand: bool,
    /// Formatted for display, so the frontend doesn't reimplement the rules.
    pub total: String,
}

#[tauri::command]
pub fn shopping_list(state: State<'_, AppState>, project_id: i32) -> Result<Vec<ShoppingLine>> {
    use crate::schema::tasks;

    let mut conn = state.conn()?;
    let rows: Vec<Material> = materials::table
        .left_join(tasks::table.on(tasks::id.nullable().eq(materials::task_id)))
        .filter(
            materials::project_id
                .eq(project_id)
                .or(tasks::project_id.eq(project_id)),
        )
        // Anything already bought or installed isn't on the shopping list.
        .filter(tasks::status.ne_all(vec!["done", "skipped"]).or(tasks::id.is_null()))
        .order((materials::position.asc(), materials::id.asc()))
        .select(Material::as_select())
        .load(&mut conn)?;

    let mut lines: Vec<ShoppingLine> = Vec::new();
    for material in rows {
        // Merge on name + unit + on-hand: same item, same trip.
        let existing = lines.iter_mut().find(|line| {
            line.name.eq_ignore_ascii_case(&material.name)
                && line.unit == material.unit
                && line.on_hand == material.on_hand
        });

        match existing {
            Some(line) => {
                line.quantity += material.quantity;
                line.total_cents += material.line_total_cents().unwrap_or(0);
                line.total = money(line.total_cents);
            }
            None => {
                let total_cents = material.line_total_cents().unwrap_or(0);
                lines.push(ShoppingLine {
                    name: material.name,
                    unit: material.unit,
                    quantity: material.quantity,
                    unit_cost_cents: material.unit_cost_cents,
                    total_cents,
                    vendor: material.vendor,
                    on_hand: material.on_hand,
                    total: money(total_cents),
                });
            }
        }
    }

    Ok(lines)
}
