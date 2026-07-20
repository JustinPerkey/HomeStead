mod artifact;
mod commands;
mod db;
mod error;
mod interchange;
mod models;
mod prompt;
mod recurrence;
mod schema;

use tauri::Manager;

use commands::AppState;

pub const DB_FILE_NAME: &str = "homestead.sqlite3";

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            // Everything stays local: the library lives in the OS app-data
            // directory, no account and no network involved.
            let data_dir = app.path().app_data_dir()?;
            let pool = db::init(&data_dir.join(DB_FILE_NAME))?;
            app.manage(AppState { pool });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::tools::list_tools,
            commands::tools::get_tool,
            commands::tools::create_tool,
            commands::tools::update_tool,
            commands::tools::delete_tool,
            commands::projects::list_projects,
            commands::projects::create_project,
            commands::projects::set_project_status,
            commands::projects::delete_project,
            commands::tasks::list_tasks,
            commands::tasks::list_subtasks,
            commands::tasks::create_task,
            commands::tasks::update_task,
            commands::tasks::delete_task,
            commands::tasks::set_recurrence,
            commands::tasks::complete_task,
            commands::bundles::list_bundles,
            commands::bundles::create_bundle,
            commands::bundles::update_bundle,
            commands::bundles::delete_bundle,
            commands::bundles::assign_task_to_bundle,
            commands::bundles::unassign_task_from_bundle,
            commands::bundles::bundle_plan,
            commands::bundles::unbundled_tasks,
            commands::materials::list_materials,
            commands::materials::create_material,
            commands::materials::update_material,
            commands::materials::delete_material,
            commands::materials::shopping_list,
            commands::materials::check_shopping_item,
            commands::session::list_task_tools,
            commands::session::link_task_tool,
            commands::session::unlink_task_tool,
            commands::session::work_session,
            commands::steps::list_steps,
            commands::steps::create_step,
            commands::steps::update_step,
            commands::steps::delete_step,
            commands::steps::reorder_steps,
            commands::artifacts::export_artifacts,
            commands::artifacts::render_artifacts,
            commands::artifacts::build_prompt,
            commands::artifacts::preview_import,
            commands::artifacts::apply_import,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
