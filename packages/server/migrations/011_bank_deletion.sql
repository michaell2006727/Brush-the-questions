ALTER TABLE banks ADD COLUMN deleted_at INTEGER;
INSERT INTO schema_migrations(version,applied_at) VALUES(11,unixepoch());
PRAGMA user_version=11;
