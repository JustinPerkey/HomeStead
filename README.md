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
  src/artifact.rs         markdown rendering + the ranking formula
  src/interchange.rs      the paste-into-any-AI exchange format (parser)
  src/prompt.rs           prompt wrapper: goals, format rules, block rendering
  src/commands/           Tauri commands, one module per domain
```

## Data model

- **tools** — name, brand, model/serial, category, battery **platform**, storage
  location, purchase date and price.
- **consumables** — blades, discs, filters; quantity on hand plus a reorder
  threshold, optionally tied to a tool.
- **projects** / **tasks** — tasks nest via `parent_task_id` for subtasks, and
  carry room, season, priority, due date, and estimated vs. actual cost. Each
  task also carries its estimate: `skill_level` and `impact` on 1-5 scales,
  `diy_minutes`, `diy_cost_cents`, and a `contractor_cost_low/high_cents` range
  so DIY and hiring out can be compared directly.
- **access_bundles** / **task_bundles** — the "while the hood is up" grouping.
  A bundle is a state the house has to be put into before work can start
  (ceiling open, water main off, ladder on the roof); `setup_minutes` is what
  opening that access costs, paid once per trip. Tasks join many bundles.
- **materials** — the planned bill of materials, with quantity, unit, unit
  cost, vendor, and an `on_hand` flag. Distinct from **parts**: a material is
  an estimate input, a part is a receipt.
- **steps** — the ordered walkthrough for a task, each with its own minutes,
  skill, and optional safety warning.
- **recurrences** — one per recurring task. `anchor_to_completion` picks whether
  the next due date is measured from the completion date (HVAC filters) or from
  the previous due date (fixed-calendar checks). `complete_task` rolls a
  recurring task forward instead of closing it.
- **parts** — what was ordered, from where, and what turned out to be wrong.
- **notes** / **attachments** — markdown write-ups and files (manuals, wiring
  diagrams, receipts) attached to any tool, project, or task. Attachment paths
  are stored relative to the app-data directory so the library stays portable.

## Artifacts

The database is the source of truth; the artifacts are a rendering of it that
any editor, phone, or AI can read. `export_artifacts` writes:

```
HOMESTEAD.md            summary, "while the hood is up" bundles, project index
projects/<slug>.md      one per project: shopping list, tasks, step-by-step
```

Existing files are overwritten — edit in the app, not in the markdown. Files
whose contents are unchanged are left alone, so exporting into a git repo
doesn't churn timestamps. `render_artifacts` returns the same markdown without
touching disk.

Ranking is one formula, in `artifact::TaskView::score`: impact scores 20 points
each, an hour of work costs 4, and $25 of spend costs 1. It is deliberately
impact-biased — the list answers "what matters", not "what is easy". Unestimated
tasks fall back to impact 3 and two hours so they still sort sensibly.

## The AI round-trip

`build_prompt` produces text to paste into any chat window: the task data as
HomeStead blocks, the goal (`estimate`, `steps`, `materials`, `bundle`,
`brainstorm`), and the format rules the reply has to follow. Paste the reply
into `preview_import` to see what would change, then `apply_import` to write it
in one transaction.

The exchange format is a fenced ```` ```homestead ```` block: `---` frontmatter,
then `## Materials`, `## Steps`, `## Notes`. Parsing is forgiving on purpose,
because the text makes a round trip through a chat window — unknown keys are
ignored, prose outside the fences is skipped, `90m` / `1.5h` / `2 days` all
parse, and `$1,234.56` survives its commas. Two rules matter:

- A field the reply leaves out is **not** written, so an AI that forgets
  `impact` cannot erase the value already on the row.
- Materials and steps are **replaced wholesale** when the reply includes them,
  because a model returns the complete list and merging line-by-line would
  duplicate everything.

See the module docs in `src-tauri/src/interchange.rs` for the full grammar and
`src-tauri/src/prompt.rs` for the rules handed to the model.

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
