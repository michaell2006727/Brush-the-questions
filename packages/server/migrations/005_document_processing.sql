CREATE TABLE import_processing (
    job_id TEXT PRIMARY KEY REFERENCES import_jobs(id) ON DELETE CASCADE,
    state TEXT NOT NULL CHECK(state IN ('queued','processing','mapping','completed','partial','failed','canceled')),
    generation INTEGER NOT NULL DEFAULT 0,
    bank_id TEXT REFERENCES banks(id),
    error TEXT NOT NULL DEFAULT '',
    question_count INTEGER NOT NULL DEFAULT 0,
    issue_count INTEGER NOT NULL DEFAULT 0,
    mapping TEXT NOT NULL DEFAULT '{}',
    result TEXT NOT NULL DEFAULT '{}'
);
INSERT INTO schema_migrations(version,applied_at) VALUES(5,unixepoch());
PRAGMA user_version=5;
