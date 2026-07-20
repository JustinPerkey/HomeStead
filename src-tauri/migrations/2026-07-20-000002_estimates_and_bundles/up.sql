-- Estimating, bundling, and step-by-step instructions.
--
-- Three additions:
--   1. Estimate columns on tasks: effort, skill, impact, DIY vs. contractor cost.
--   2. access_bundles: "while the hood is up" grouping, many-to-many with tasks.
--   3. materials + steps: the bill of materials and the walkthrough that make up
--      a project's own artifact.

-- ------------------------------------------------------------ estimates
-- skill_level and impact are 1..5 scales:
--   skill  1 = hand tools and patience, 3 = confident DIY, 5 = licensed trade.
--   impact 1 = cosmetic nicety, 3 = real quality-of-life, 5 = prevents damage
--          or failure.
-- Contractor pricing is a low/high range because quotes always are.
ALTER TABLE tasks ADD COLUMN skill_level INTEGER;
ALTER TABLE tasks ADD COLUMN impact INTEGER;
ALTER TABLE tasks ADD COLUMN diy_minutes INTEGER;
ALTER TABLE tasks ADD COLUMN diy_cost_cents INTEGER;
ALTER TABLE tasks ADD COLUMN contractor_cost_low_cents INTEGER;
ALTER TABLE tasks ADD COLUMN contractor_cost_high_cents INTEGER;
ALTER TABLE tasks ADD COLUMN permit_required BOOLEAN NOT NULL DEFAULT 0;

-- ------------------------------------------------------------- bundles
-- An access bundle is a state the house has to be put into before any of its
-- tasks can start: ceiling open, water main off, scaffolding up, on the roof.
-- Getting into that state costs real time (setup_minutes), which is exactly
-- why it pays to do everything in the bundle at once.
CREATE TABLE access_bundles (
    id                INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
    -- Stable identifier used in exported artifacts and AI round-trips.
    slug              TEXT NOT NULL UNIQUE,
    name              TEXT NOT NULL,
    description       TEXT,
    room              TEXT,
    -- What has to be true before work starts, e.g. "water main off at street".
    preconditions     TEXT,
    -- Minutes to open and re-close the access, paid once per trip.
    setup_minutes     INTEGER,
    created_at        TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at        TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX idx_access_bundles_room ON access_bundles (room);

-- A task can belong to several bundles: replacing a bath fan is both
-- "hall-bath-ceiling-open" and "attic-access".
CREATE TABLE task_bundles (
    task_id           INTEGER NOT NULL REFERENCES tasks (id) ON DELETE CASCADE,
    bundle_id         INTEGER NOT NULL REFERENCES access_bundles (id) ON DELETE CASCADE,
    PRIMARY KEY (task_id, bundle_id)
);

CREATE INDEX idx_task_bundles_bundle_id ON task_bundles (bundle_id);

-- ----------------------------------------------------------- materials
-- The planned bill of materials, as opposed to `parts`, which is the
-- procurement log (what was actually ordered, and what came back wrong).
-- A material line is what an estimate is built from; a part row is a receipt.
CREATE TABLE materials (
    id                INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
    task_id           INTEGER REFERENCES tasks (id) ON DELETE CASCADE,
    project_id        INTEGER REFERENCES projects (id) ON DELETE CASCADE,
    name              TEXT NOT NULL,
    spec              TEXT,
    quantity          REAL NOT NULL DEFAULT 1,
    unit              TEXT NOT NULL DEFAULT 'each',
    unit_cost_cents   INTEGER,
    vendor            TEXT,
    sku               TEXT,
    url               TEXT,
    -- True when it is already in the garage and shouldn't be re-bought.
    on_hand           BOOLEAN NOT NULL DEFAULT 0,
    notes             TEXT,
    position          INTEGER NOT NULL DEFAULT 0,
    created_at        TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at        TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX idx_materials_task_id ON materials (task_id);
CREATE INDEX idx_materials_project_id ON materials (project_id);

-- --------------------------------------------------------------- steps
-- Ordered walkthrough for one task. Per-step minutes and skill make the task
-- totals auditable instead of a single guessed number.
CREATE TABLE steps (
    id                INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
    task_id           INTEGER NOT NULL REFERENCES tasks (id) ON DELETE CASCADE,
    position          INTEGER NOT NULL DEFAULT 0,
    instruction       TEXT NOT NULL,
    minutes           INTEGER,
    skill_level       INTEGER,
    -- Safety callout surfaced before the step in exported artifacts.
    warning           TEXT,
    created_at        TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at        TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX idx_steps_task_position ON steps (task_id, position);
