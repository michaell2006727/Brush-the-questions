CREATE TABLE question_favorites (
    owner_id TEXT NOT NULL,
    bank_id TEXT NOT NULL,
    question_id TEXT NOT NULL,
    created_at INTEGER NOT NULL DEFAULT (unixepoch()),
    PRIMARY KEY(owner_id,bank_id,question_id),
    FOREIGN KEY(bank_id,owner_id) REFERENCES banks(id,owner_id)
);
ALTER TABLE practice_sessions ADD COLUMN request_scope_key TEXT NOT NULL DEFAULT '';
UPDATE practice_sessions SET request_scope_key=scope_key;
INSERT INTO schema_migrations(version,applied_at) VALUES(9,unixepoch());
PRAGMA user_version=9;
