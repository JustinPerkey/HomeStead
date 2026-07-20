-- HomeStead initial schema.
-- Timestamps are stored as SQLite TIMESTAMP and mapped to chrono::NaiveDateTime (UTC).
-- Money is stored in integer cents to avoid float rounding.

CREATE TABLE tools (
    id                INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
    name              TEXT NOT NULL,
    brand             TEXT,
    model_number      TEXT,
    serial_number     TEXT,
    category          TEXT,
    -- Battery/accessory ecosystem, e.g. "Makita 18V LXT", "DeWalt 20V MAX".
    platform          TEXT,
    storage_location  TEXT,
    purchase_date     DATE,
    purchase_price_cents INTEGER,
    quantity          INTEGER NOT NULL DEFAULT 1,
    notes             TEXT,
    created_at        TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at        TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX idx_tools_name ON tools (name);
CREATE INDEX idx_tools_category ON tools (category);
CREATE INDEX idx_tools_platform ON tools (platform);

-- Blades, sanding discs, bits, filters: things that get used up.
CREATE TABLE consumables (
    id                INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
    -- Optional owning tool (e.g. discs that belong to a specific sander).
    tool_id           INTEGER REFERENCES tools (id) ON DELETE SET NULL,
    name              TEXT NOT NULL,
    spec              TEXT,
    quantity_on_hand  INTEGER NOT NULL DEFAULT 0,
    unit              TEXT NOT NULL DEFAULT 'each',
    reorder_threshold INTEGER,
    storage_location  TEXT,
    notes             TEXT,
    created_at        TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at        TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX idx_consumables_tool_id ON consumables (tool_id);

CREATE TABLE projects (
    id                INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
    name              TEXT NOT NULL,
    room              TEXT,
    description       TEXT,
    -- planned | active | blocked | done | abandoned
    status            TEXT NOT NULL DEFAULT 'planned',
    -- 0 = none, 1 = low .. 4 = urgent
    priority          INTEGER NOT NULL DEFAULT 0,
    season            TEXT,
    due_date          DATE,
    budget_cents      INTEGER,
    created_at        TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at        TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX idx_projects_status ON projects (status);

CREATE TABLE tasks (
    id                INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
    project_id        INTEGER REFERENCES projects (id) ON DELETE CASCADE,
    -- Subtasks point at their parent; top-level tasks leave this NULL.
    parent_task_id    INTEGER REFERENCES tasks (id) ON DELETE CASCADE,
    title             TEXT NOT NULL,
    notes             TEXT,
    room              TEXT,
    -- todo | in_progress | blocked | done | skipped
    status            TEXT NOT NULL DEFAULT 'todo',
    priority          INTEGER NOT NULL DEFAULT 0,
    season            TEXT,
    due_date          DATE,
    estimated_cost_cents INTEGER,
    actual_cost_cents    INTEGER,
    position          INTEGER NOT NULL DEFAULT 0,
    completed_at      TIMESTAMP,
    created_at        TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at        TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX idx_tasks_project_id ON tasks (project_id);
CREATE INDEX idx_tasks_parent_task_id ON tasks (parent_task_id);
CREATE INDEX idx_tasks_status_due ON tasks (status, due_date);

-- Recurring maintenance. One row per recurring task template.
CREATE TABLE recurrences (
    id                INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
    task_id           INTEGER NOT NULL UNIQUE REFERENCES tasks (id) ON DELETE CASCADE,
    -- day | week | month | year
    interval_unit     TEXT NOT NULL,
    interval_count    INTEGER NOT NULL DEFAULT 1,
    -- When true, the next due date is measured from the completion date rather
    -- than the previous due date (HVAC filters vs. fixed-calendar checks).
    anchor_to_completion BOOLEAN NOT NULL DEFAULT 1,
    last_completed_on DATE,
    next_due_on       DATE,
    active            BOOLEAN NOT NULL DEFAULT 1,
    created_at        TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at        TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX idx_recurrences_next_due ON recurrences (active, next_due_on);

-- Which tools a task needs.
CREATE TABLE task_tools (
    task_id           INTEGER NOT NULL REFERENCES tasks (id) ON DELETE CASCADE,
    tool_id           INTEGER NOT NULL REFERENCES tools (id) ON DELETE CASCADE,
    PRIMARY KEY (task_id, tool_id)
);

-- Parts ordered for a task: what you bought, and what didn't work.
CREATE TABLE parts (
    id                INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
    task_id           INTEGER REFERENCES tasks (id) ON DELETE CASCADE,
    project_id        INTEGER REFERENCES projects (id) ON DELETE CASCADE,
    name              TEXT NOT NULL,
    part_number       TEXT,
    vendor            TEXT,
    url               TEXT,
    quantity          INTEGER NOT NULL DEFAULT 1,
    cost_cents        INTEGER,
    -- needed | ordered | received | installed | returned | wrong_part
    status            TEXT NOT NULL DEFAULT 'needed',
    ordered_on        DATE,
    notes             TEXT,
    created_at        TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at        TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX idx_parts_task_id ON parts (task_id);
CREATE INDEX idx_parts_project_id ON parts (project_id);

-- Free-form written knowledge: step-by-step instructions, torque specs,
-- paint codes, "what didn't work". Attached to any entity.
CREATE TABLE notes (
    id                INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
    -- tool | consumable | project | task
    entity_type       TEXT NOT NULL,
    entity_id         INTEGER NOT NULL,
    title             TEXT NOT NULL,
    body_markdown     TEXT NOT NULL DEFAULT '',
    created_at        TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at        TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX idx_notes_entity ON notes (entity_type, entity_id);

-- Files copied into the app data directory: photos, manuals, wiring diagrams.
CREATE TABLE attachments (
    id                INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
    entity_type       TEXT NOT NULL,
    entity_id         INTEGER NOT NULL,
    -- photo | manual | diagram | receipt | other
    kind              TEXT NOT NULL DEFAULT 'other',
    title             TEXT,
    -- Path relative to the app data directory, not an absolute path, so the
    -- library stays portable if the data folder moves.
    relative_path     TEXT NOT NULL,
    mime_type         TEXT,
    byte_size         INTEGER,
    created_at        TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX idx_attachments_entity ON attachments (entity_type, entity_id);
