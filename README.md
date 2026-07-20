# HomeStead

Your home projects, organized. Track the tools you own, manage tasks by room or project, and attach manuals, specs, and step-by-step notes right where you need them. Recurring maintenance reminders keep filters, irrigation, and seasonal chores on schedule. Local-first, offline-friendly, no subscriptions.

## Stack

| Layer     | Choice                                     |
| --------- | ------------------------------------------ |
| Shell     | Tauri 2 (Rust)                             |
| Frontend  | React 19 + TypeScript + Vite               |
| Storage   | SQLite via Diesel (bundled, no system deps)|

Everything is local. The database lives in the OS app-data directory as
`homestead.sqlite3` — on Windows, `%APPDATA%\com.homestead.app\`.

## Development

```sh
npm install
npm run tauri dev     # Vite dev server + Tauri window
npm run tauri build   # production bundle
```

Rust-only checks:

```sh
cd src-tauri
cargo test
cargo clippy --all-targets
```

## Layout

```
src/                      React frontend
  api.ts                  typed wrappers over the Tauri commands
  types.ts                TS mirrors of the Rust models
src-tauri/
  migrations/             Diesel SQL migrations, embedded into the binary
  src/schema.rs           Diesel table definitions (generated)
  src/models.rs           row structs, insert structs, patch structs
  src/db.rs               r2d2 pool, SQLite pragmas, migration runner
  src/recurrence.rs       date arithmetic for recurring maintenance
  src/commands/           Tauri commands, one module per domain
```

## Data model

- **tools** — name, brand, model/serial, category, battery **platform**, storage
  location, purchase date and price.
- **consumables** — blades, discs, filters; quantity on hand plus a reorder
  threshold, optionally tied to a tool.
- **projects** / **tasks** — tasks nest via `parent_task_id` for subtasks, and
  carry room, season, priority, due date, and estimated vs. actual cost.
- **recurrences** — one per recurring task. `anchor_to_completion` picks whether
  the next due date is measured from the completion date (HVAC filters) or from
  the previous due date (fixed-calendar checks). `complete_task` rolls a
  recurring task forward instead of closing it.
- **parts** — what was ordered, from where, and what turned out to be wrong.
- **notes** / **attachments** — markdown write-ups and files (manuals, wiring
  diagrams, receipts) attached to any tool, project, or task. Attachment paths
  are stored relative to the app-data directory so the library stays portable.

Schema changes go in a new folder under `src-tauri/migrations/`, then regenerate
`schema.rs`:

```sh
cargo install diesel_cli --no-default-features --features sqlite-bundled
cd src-tauri && diesel print-schema > src/schema.rs
```

## Adding a command

1. Write the function in `src-tauri/src/commands/<domain>.rs` with
   `#[tauri::command]`, taking `State<'_, AppState>`.
2. Register it in the `generate_handler!` list in `src-tauri/src/lib.rs`.
3. Add the typed wrapper to `src/api.ts`.

Command errors are `crate::error::Error`, which serializes to a plain string on
the frontend — use `errorMessage()` from `src/api.ts` to unwrap it.
