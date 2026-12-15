ALTER TABLE practice_sessions ADD COLUMN mode TEXT NOT NULL DEFAULT 'sequence' CHECK(mode IN ('sequence','random'));
CREATE INDEX practice_by_owner_bank_mode ON practice_sessions(owner_id,bank_id,mode,updated_at);
INSERT INTO schema_migrations(version,applied_at) VALUES(7,unixepoch());
PRAGMA user_version=7;
