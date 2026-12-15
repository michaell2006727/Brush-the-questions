CREATE TABLE practice_sessions (
    id TEXT PRIMARY KEY,
    owner_id TEXT NOT NULL REFERENCES accounts(id),
    bank_id TEXT NOT NULL,
    request_id TEXT NOT NULL,
    questions TEXT NOT NULL CHECK(json_valid(questions)),
    state TEXT NOT NULL CHECK(json_valid(state)),
    version INTEGER NOT NULL DEFAULT 0 CHECK(version >= 0),
    created_at INTEGER NOT NULL DEFAULT (unixepoch()),
    updated_at INTEGER NOT NULL DEFAULT (unixepoch()),
    UNIQUE(owner_id,request_id),
    FOREIGN KEY(bank_id,owner_id) REFERENCES banks(id,owner_id)
);
CREATE INDEX practice_by_owner_bank ON practice_sessions(owner_id,bank_id,updated_at);
CREATE TABLE practice_saves (
    session_id TEXT NOT NULL REFERENCES practice_sessions(id),
    request_id TEXT NOT NULL,
    payload_hash TEXT NOT NULL,
    result_version INTEGER NOT NULL,
    PRIMARY KEY(session_id,request_id)
);
INSERT INTO schema_migrations(version,applied_at) VALUES(6,unixepoch());
PRAGMA user_version=6;
