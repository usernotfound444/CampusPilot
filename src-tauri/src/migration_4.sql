CREATE TABLE IF NOT EXISTS attachments(id TEXT PRIMARY KEY, record_id TEXT NOT NULL REFERENCES records(id) ON DELETE CASCADE, path TEXT NOT NULL, storage TEXT NOT NULL CHECK(storage IN ('managed','linked')), filename TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS idx_attachments_record ON attachments(record_id);
INSERT OR IGNORE INTO migrations(version) VALUES(4);
