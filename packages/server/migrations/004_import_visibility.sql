ALTER TABLE import_jobs ADD COLUMN hidden INTEGER NOT NULL DEFAULT 0 CHECK(hidden IN (0, 1));
INSERT INTO schema_migrations (version, applied_at) VALUES (4, unixepoch());
PRAGMA user_version = 4;
