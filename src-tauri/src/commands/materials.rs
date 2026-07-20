//! The planned bill of materials. `parts` records what was actually ordered;
//! these rows are what the estimates are built from.

use std::collections::HashSet;

use diesel::prelude::*;
use tauri::State;

use super::{now, AppState};
use crate::artifact::money;
use crate::error::{Error, Result};
use crate::models::{Material, MaterialPatch, NewMaterial, NewTool, Tool};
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

/// What to build a shopping list from: a whole project, a whole access bundle
/// (one trip's worth of work), or a single task. Exactly one must be set.
#[derive(Debug, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShoppingScope {
    pub project_id: Option<i32>,
    pub bundle_id: Option<i32>,
    pub task_id: Option<i32>,
}

/// One line of a shopping list, with identical items merged so you don't buy
/// three separate tubes of the same sealant.
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShoppingLine {
    pub name: String,
    pub unit: String,
    pub quantity: f64,
    pub unit_cost_cents: Option<i32>,
    /// What's still to spend: anything already checked off counts as zero.
    pub total_cents: i32,
    pub vendor: Option<String>,
    /// Checked means there's nothing to buy: every material merged into this
    /// line is on hand, or the item is already in the tool library.
    pub checked: bool,
    /// Set when the tool library already has this by name. The line stays
    /// visible — it's still part of the job — but it costs nothing and can't
    /// be unchecked from here.
    pub owned: bool,
    /// The rows this line was merged from — what a check writes back to.
    pub material_ids: Vec<i32>,
    /// Formatted for display, so the frontend doesn't reimplement the rules.
    pub total: String,
}

/// Materials in scope, already ordered. Done and skipped tasks drop out of the
/// project and bundle lists; asking for one task by id always answers.
fn materials_in_scope(
    conn: &mut SqliteConnection,
    scope: &ShoppingScope,
) -> Result<Vec<Material>> {
    use crate::schema::{task_bundles, tasks};

    const CLOSED: [&str; 2] = ["done", "skipped"];

    let mut q = materials::table.into_boxed();

    match (scope.project_id, scope.bundle_id, scope.task_id) {
        (Some(project_id), None, None) => {
            let open: Vec<i32> = tasks::table
                .filter(tasks::project_id.eq(project_id))
                .filter(tasks::status.ne_all(CLOSED))
                .select(tasks::id)
                .load(conn)?;
            // Materials hang off either the project itself or one of its tasks.
            q = q.filter(
                materials::project_id
                    .eq(project_id)
                    .or(materials::task_id.eq_any(open)),
            );
        }
        (None, Some(bundle_id), None) => {
            let open: Vec<i32> = task_bundles::table
                .inner_join(tasks::table.on(tasks::id.eq(task_bundles::task_id)))
                .filter(task_bundles::bundle_id.eq(bundle_id))
                .filter(tasks::status.ne_all(CLOSED))
                .select(tasks::id)
                .load(conn)?;
            if open.is_empty() {
                return Ok(Vec::new());
            }
            q = q.filter(materials::task_id.eq_any(open));
        }
        (None, None, Some(task_id)) => {
            q = q.filter(materials::task_id.eq(task_id));
        }
        _ => {
            return Err(Error::Invalid(
                "a shopping list needs exactly one of projectId, bundleId, or taskId".into(),
            ))
        }
    }

    Ok(q.order((materials::position.asc(), materials::id.asc()))
        .select(Material::as_select())
        .load(conn)?)
}

#[tauri::command]
pub fn shopping_list(state: State<'_, AppState>, scope: ShoppingScope) -> Result<Vec<ShoppingLine>> {
    let mut conn = state.conn()?;
    shopping_lines(&mut conn, &scope)
}

/// Every tool name, lowercased, for matching materials against what's owned.
fn owned_names(conn: &mut SqliteConnection) -> Result<HashSet<String>> {
    use crate::schema::tools;

    let names: Vec<String> = tools::table.select(tools::name).load(conn)?;
    Ok(names
        .into_iter()
        .map(|name| name.trim().to_lowercase())
        .collect())
}

fn shopping_lines(conn: &mut SqliteConnection, scope: &ShoppingScope) -> Result<Vec<ShoppingLine>> {
    let rows = materials_in_scope(conn, scope)?;
    merge_lines(conn, rows)
}

/// The merged buy list for an explicit set of tasks. A work session is picked
/// by hand, so it has no single scope to ask for — but the merge rules, and so
/// the lines the user sees, have to be the same ones everywhere else uses.
pub fn lines_for_tasks(conn: &mut SqliteConnection, task_ids: &[i32]) -> Result<Vec<ShoppingLine>> {
    if task_ids.is_empty() {
        return Ok(Vec::new());
    }

    let rows = materials::table
        .filter(materials::task_id.eq_any(task_ids.to_vec()))
        .order((materials::position.asc(), materials::id.asc()))
        .select(Material::as_select())
        .load(conn)?;
    merge_lines(conn, rows)
}

fn merge_lines(conn: &mut SqliteConnection, rows: Vec<Material>) -> Result<Vec<ShoppingLine>> {
    let owned = owned_names(conn)?;

    let mut lines: Vec<ShoppingLine> = Vec::new();
    for material in rows {
        // Already in the tool library: it stays on the list so the job still
        // reads complete, but there's nothing left to buy.
        let is_owned = owned.contains(&material.name.trim().to_lowercase());
        let cost = if is_owned {
            0
        } else {
            material.line_total_cents().unwrap_or(0)
        };

        // Merge on name + unit: same item, same trip. On-hand is deliberately
        // not part of the key, so checking one row doesn't split the line.
        let existing = lines
            .iter_mut()
            .find(|line| line.name.eq_ignore_ascii_case(&material.name) && line.unit == material.unit);

        match existing {
            Some(line) => {
                line.quantity += material.quantity;
                line.total_cents += cost;
                line.total = money(line.total_cents);
                line.checked = line.checked && (material.on_hand || is_owned);
                line.material_ids.push(material.id);
            }
            None => {
                lines.push(ShoppingLine {
                    name: material.name,
                    unit: material.unit,
                    quantity: material.quantity,
                    unit_cost_cents: material.unit_cost_cents,
                    total_cents: cost,
                    vendor: material.vendor,
                    checked: material.on_hand || is_owned,
                    owned: is_owned,
                    material_ids: vec![material.id],
                    total: money(cost),
                });
            }
        }
    }

    Ok(lines)
}

/// The category stamped on tools filed from a shopping list. Unchecking a line
/// is allowed to take these back out again; anything you entered by hand in the
/// tool library is left alone.
const FROM_LIST: &str = "Material";

/// What checking a line off did, so the UI can say where the item went.
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShoppingCheckResult {
    /// The tool row this item now lives in, when checking put it there.
    pub tool: Option<Tool>,
    /// False when a tool of that name already existed and was left alone.
    pub tool_created: bool,
    /// Unchecking pulled the auto-filed tool row back out.
    pub tool_removed: bool,
}

/// Check a shopping line off: the materials become on-hand, and the item lands
/// in the tool library so the next project can see you already have it.
///
/// Unchecking is the undo: the materials go back on the list, and a tool row
/// that this feature filed is removed with them. A tool you added yourself
/// stays — owning it is a separate fact from needing it here.
#[tauri::command]
pub fn check_shopping_item(
    state: State<'_, AppState>,
    material_ids: Vec<i32>,
    checked: bool,
) -> Result<ShoppingCheckResult> {
    let mut conn = state.conn()?;
    check_off(&mut conn, &material_ids, checked)
}

fn check_off(
    conn: &mut SqliteConnection,
    material_ids: &[i32],
    checked: bool,
) -> Result<ShoppingCheckResult> {
    use crate::schema::tools;

    if material_ids.is_empty() {
        return Err(Error::Invalid("no materials to check off".into()));
    }

    conn.transaction::<_, Error, _>(|conn| {
        let rows: Vec<Material> = materials::table
            .filter(materials::id.eq_any(material_ids.to_vec()))
            .select(Material::as_select())
            .load(conn)?;
        let first = rows
            .first()
            .ok_or_else(|| Error::NotFound("shopping line".to_string()))?;

        diesel::update(materials::table.filter(materials::id.eq_any(material_ids.to_vec())))
            .set((materials::on_hand.eq(checked), materials::updated_at.eq(now())))
            .execute(conn)?;

        if !checked {
            let removed = diesel::delete(
                tools::table
                    .filter(tools::name.like(first.name.clone()))
                    .filter(tools::category.eq(FROM_LIST)),
            )
            .execute(conn)?;
            return Ok(ShoppingCheckResult {
                tool: None,
                tool_created: false,
                tool_removed: removed > 0,
            });
        }

        // Don't create a second row for something already in the library.
        let existing: Option<Tool> = tools::table
            .filter(tools::name.like(first.name.clone()))
            .select(Tool::as_select())
            .first(conn)
            .optional()?;
        if let Some(tool) = existing {
            return Ok(ShoppingCheckResult {
                tool: Some(tool),
                tool_created: false,
                tool_removed: false,
            });
        }

        let quantity: f64 = rows.iter().map(|row| row.quantity).sum();
        let tool = diesel::insert_into(tools::table)
            .values(&NewTool {
                name: first.name.clone(),
                category: Some(FROM_LIST.into()),
                notes: Some(format!("From a shopping list: {quantity} {}", first.unit)),
                purchase_price_cents: first.unit_cost_cents,
                ..NewTool::default()
            })
            .returning(Tool::as_returning())
            .get_result(conn)?;

        Ok(ShoppingCheckResult {
            tool: Some(tool),
            tool_created: true,
            tool_removed: false,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{test_pool, DbConn};
    use crate::models::{NewTask, Task};
    use crate::schema::{task_bundles, tasks, tools};

    fn task(conn: &mut DbConn, title: &str) -> Task {
        diesel::insert_into(tasks::table)
            .values(NewTask {
                title: title.into(),
                ..Default::default()
            })
            .returning(Task::as_returning())
            .get_result(conn)
            .unwrap()
    }

    fn material(conn: &mut DbConn, task_id: i32, name: &str, quantity: f64) -> Material {
        diesel::insert_into(materials::table)
            .values(NewMaterial {
                task_id: Some(task_id),
                name: name.into(),
                quantity: Some(quantity),
                unit: Some("each".into()),
                unit_cost_cents: Some(500),
                ..Default::default()
            })
            .returning(Material::as_returning())
            .get_result(conn)
            .unwrap()
    }

    fn task_lines(conn: &mut DbConn, task_id: i32) -> Vec<ShoppingLine> {
        shopping_lines(
            conn,
            &ShoppingScope {
                task_id: Some(task_id),
                ..Default::default()
            },
        )
        .unwrap()
    }

    #[test]
    fn a_bundle_list_merges_the_same_item_across_its_tasks() {
        let pool = test_pool();
        let mut conn = pool.get().unwrap();
        let bundle = diesel::insert_into(crate::schema::access_bundles::table)
            .values(crate::models::NewAccessBundle {
                slug: Some("attic".into()),
                name: "Attic access".into(),
                ..Default::default()
            })
            .returning(crate::models::AccessBundle::as_returning())
            .get_result(&mut conn)
            .unwrap();

        let insulate = task(&mut conn, "Add insulation");
        let seal = task(&mut conn, "Seal the top plates");
        for task_id in [insulate.id, seal.id] {
            diesel::insert_into(task_bundles::table)
                .values((
                    task_bundles::task_id.eq(task_id),
                    task_bundles::bundle_id.eq(bundle.id),
                ))
                .execute(&mut conn)
                .unwrap();
        }
        material(&mut conn, insulate.id, "Foam sealant", 2.0);
        material(&mut conn, seal.id, "foam sealant", 3.0);

        let lines = shopping_lines(
            &mut conn,
            &ShoppingScope {
                bundle_id: Some(bundle.id),
                ..Default::default()
            },
        )
        .unwrap();

        assert_eq!(lines.len(), 1, "the same item across two tasks is one buy");
        assert_eq!(lines[0].quantity, 5.0);
        assert_eq!(lines[0].total_cents, 2500);
    }

    #[test]
    fn a_task_list_covers_only_that_task() {
        let pool = test_pool();
        let mut conn = pool.get().unwrap();
        let mine = task(&mut conn, "Replace the fan");
        let other = task(&mut conn, "Paint the ceiling");
        material(&mut conn, mine.id, "Fan", 1.0);
        material(&mut conn, other.id, "Primer", 1.0);

        let lines = shopping_lines(
            &mut conn,
            &ShoppingScope {
                task_id: Some(mine.id),
                ..Default::default()
            },
        )
        .unwrap();

        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].name, "Fan");
    }

    #[test]
    fn checking_a_line_off_stocks_it_as_a_tool_once() {
        let pool = test_pool();
        let mut conn = pool.get().unwrap();
        let task = task(&mut conn, "Hang the shelf");
        let bracket = material(&mut conn, task.id, "Shelf bracket", 4.0);

        let first = check_off(&mut conn, &[bracket.id], true).unwrap();
        assert!(first.tool_created);
        assert_eq!(first.tool.unwrap().name, "Shelf bracket");

        // Checking the same thing again from another list doesn't duplicate it.
        let again = check_off(&mut conn, &[bracket.id], true).unwrap();
        assert!(!again.tool_created, "no second row for the same item");
        assert_eq!(tools::table.count().get_result::<i64>(&mut conn).unwrap(), 1);
    }

    /// Unchecking is undo: the row this feature filed goes away again, or the
    /// line would stay stuck as owned with no way back.
    #[test]
    fn unchecking_takes_the_auto_filed_tool_back_out() {
        let pool = test_pool();
        let mut conn = pool.get().unwrap();
        let task = task(&mut conn, "Hang the shelf");
        let bracket = material(&mut conn, task.id, "Shelf bracket", 4.0);

        check_off(&mut conn, &[bracket.id], true).unwrap();
        let undone = check_off(&mut conn, &[bracket.id], false).unwrap();

        assert!(undone.tool_removed);
        assert_eq!(tools::table.count().get_result::<i64>(&mut conn).unwrap(), 0);

        let lines = task_lines(&mut conn, task.id);
        assert!(!lines[0].checked, "back on the list");
        assert_eq!(lines[0].total_cents, 2000);
    }

    /// A tool entered by hand is the user's record, not ours to delete.
    #[test]
    fn unchecking_leaves_a_hand_entered_tool_alone() {
        let pool = test_pool();
        let mut conn = pool.get().unwrap();
        diesel::insert_into(tools::table)
            .values(NewTool {
                name: "Impact driver".into(),
                ..Default::default()
            })
            .execute(&mut conn)
            .unwrap();
        let task = task(&mut conn, "Hang the shelf");
        let driver = material(&mut conn, task.id, "Impact driver", 1.0);

        let undone = check_off(&mut conn, &[driver.id], false).unwrap();

        assert!(!undone.tool_removed);
        assert_eq!(tools::table.count().get_result::<i64>(&mut conn).unwrap(), 1);
    }

    /// The point of the tool library: it stays on the materials list, but it's
    /// already ticked and costs nothing on the next trip.
    #[test]
    fn something_already_in_the_tool_library_starts_checked_off() {
        let pool = test_pool();
        let mut conn = pool.get().unwrap();
        diesel::insert_into(tools::table)
            .values(NewTool {
                name: "impact driver".into(),
                ..Default::default()
            })
            .execute(&mut conn)
            .unwrap();

        let task = task(&mut conn, "Hang the shelf");
        material(&mut conn, task.id, "Impact driver", 1.0);
        material(&mut conn, task.id, "Shelf bracket", 4.0);

        let lines = task_lines(&mut conn, task.id);
        assert_eq!(lines.len(), 2, "owned items stay on the materials list");

        let driver = &lines[0];
        assert!(driver.owned && driver.checked, "owned means nothing to buy");
        assert_eq!(driver.total_cents, 0);

        let bracket = &lines[1];
        assert!(!bracket.owned && !bracket.checked);
        assert_eq!(bracket.total_cents, 2000, "only the unowned line costs");
    }

    #[test]
    fn a_checked_line_costs_nothing_but_stays_visible() {
        let pool = test_pool();
        let mut conn = pool.get().unwrap();
        let task = task(&mut conn, "Hang the shelf");
        let bracket = material(&mut conn, task.id, "Shelf bracket", 4.0);
        check_off(&mut conn, &[bracket.id], true).unwrap();

        let lines = shopping_lines(
            &mut conn,
            &ShoppingScope {
                task_id: Some(task.id),
                ..Default::default()
            },
        )
        .unwrap();

        assert_eq!(lines.len(), 1);
        assert!(lines[0].checked);
        assert_eq!(lines[0].total_cents, 0, "already bought, nothing left to spend");
    }
}
