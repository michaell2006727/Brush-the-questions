ALTER TABLE practice_sessions ADD COLUMN scope_key TEXT NOT NULL DEFAULT '';
CREATE INDEX practice_by_owner_scope ON practice_sessions(owner_id,bank_id,mode,scope_key,updated_at);
INSERT INTO schema_migrations(version,applied_at) VALUES(8,unixepoch());
PRAGMA user_version=8;
