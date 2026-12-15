ALTER TABLE practice_sessions ADD COLUMN writer_device TEXT NOT NULL DEFAULT '';
INSERT INTO schema_migrations(version,applied_at) VALUES(10,unixepoch());
PRAGMA user_version=10;
