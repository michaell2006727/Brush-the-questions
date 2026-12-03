CREATE TABLE banks (
    id TEXT PRIMARY KEY,
    owner_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    title TEXT NOT NULL CHECK(length(title) BETWEEN 1 AND 100),
    created_at INTEGER NOT NULL,
    UNIQUE(id, owner_id)
);
CREATE INDEX banks_by_owner ON banks(owner_id, created_at, id);

CREATE TABLE bank_attachments (
    id TEXT PRIMARY KEY,
    bank_id TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    kind TEXT NOT NULL CHECK(kind IN ('original', 'image')),
    media_type TEXT NOT NULL,
    content BLOB NOT NULL CHECK(length(content) > 0),
    FOREIGN KEY(bank_id, owner_id) REFERENCES banks(id, owner_id) ON DELETE CASCADE,
    UNIQUE(id, bank_id, owner_id)
);
CREATE INDEX bank_attachments_by_bank ON bank_attachments(bank_id, owner_id);

CREATE TABLE bank_question_revisions (
    bank_id TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    question_id TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK(revision > 0),
    original_payload TEXT NOT NULL CHECK(json_valid(original_payload)),
    source_attachment_id TEXT NOT NULL,
    source_location TEXT NOT NULL CHECK(length(source_location) > 0),
    PRIMARY KEY(bank_id, question_id, revision),
    FOREIGN KEY(bank_id, owner_id) REFERENCES banks(id, owner_id) ON DELETE CASCADE,
    FOREIGN KEY(source_attachment_id, bank_id, owner_id)
        REFERENCES bank_attachments(id, bank_id, owner_id)
);

CREATE TABLE bank_question_images (
    bank_id TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    question_id TEXT NOT NULL,
    revision INTEGER NOT NULL,
    image_id TEXT NOT NULL,
    PRIMARY KEY(bank_id, question_id, revision, image_id),
    FOREIGN KEY(bank_id, question_id, revision)
        REFERENCES bank_question_revisions(bank_id, question_id, revision) ON DELETE CASCADE,
    FOREIGN KEY(image_id, bank_id, owner_id)
        REFERENCES bank_attachments(id, bank_id, owner_id)
);

INSERT INTO schema_migrations (version, applied_at) VALUES (2, unixepoch());
PRAGMA user_version = 2;
