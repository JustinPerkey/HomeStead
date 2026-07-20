DROP TABLE steps;
DROP TABLE materials;
DROP TABLE task_bundles;
DROP TABLE access_bundles;

-- DROP COLUMN needs SQLite 3.35+; libsqlite3-sys bundles a newer build.
ALTER TABLE tasks DROP COLUMN permit_required;
ALTER TABLE tasks DROP COLUMN contractor_cost_high_cents;
ALTER TABLE tasks DROP COLUMN contractor_cost_low_cents;
ALTER TABLE tasks DROP COLUMN diy_cost_cents;
ALTER TABLE tasks DROP COLUMN diy_minutes;
ALTER TABLE tasks DROP COLUMN impact;
ALTER TABLE tasks DROP COLUMN skill_level;
