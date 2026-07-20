mod commands;
mod db;
mod error;
mod models;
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
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
