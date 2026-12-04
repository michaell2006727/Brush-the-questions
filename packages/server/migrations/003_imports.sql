CREATE TABLE import_jobs (
    id TEXT PRIMARY KEY,
    owner_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    request_id TEXT NOT NULL,
    filename TEXT NOT NULL,
    mode TEXT NOT NULL CHECK(mode IN ('direct','agent')),
    status TEXT NOT NULL CHECK(status IN ('uploaded','canceled')),
    content BLOB NOT NULL,
    created_at INTEGER NOT NULL,
    UNIQUE(owner_id, request_id)
);
CREATE INDEX imports_by_owner ON import_jobs(owner_id, created_at, id);
INSERT INTO schema_migrations (version, applied_at) VALUES (3, unixepoch());
PRAGMA user_version = 3;
