-- Only populated between confirmation and the atomic workspace replacement.
-- If the WebView exits early, the next launch must return its drafts first.
CREATE TABLE restore_guard (
  id INTEGER PRIMARY KEY CHECK(id=1),
  token TEXT NOT NULL,
  preferences TEXT NOT NULL CHECK(json_valid(preferences))
) STRICT;

-- Grants and live approval tickets are session-only.
-- No argument, file content, approval token or model output goes in this log.
CREATE TABLE tool_runs (
 id INTEGER PRIMARY KEY AUTOINCREMENT,
 task INTEGER NOT NULL REFERENCES tasks(id),
 revision INTEGER NOT NULL,
 policy INTEGER NOT NULL,
 kind TEXT NOT NULL,
 target TEXT NOT NULL,
 state TEXT NOT NULL CHECK(state IN ('preview','running','cancelled','interrupted','failed','succeeded')),
 reason TEXT NOT NULL DEFAULT '',
 bytes INTEGER,
 digest TEXT,
 updated INTEGER NOT NULL DEFAULT (unixepoch())
) STRICT;
CREATE INDEX tool_history ON tool_runs(task,id DESC);
CREATE UNIQUE INDEX tool_one_active ON tool_runs(state) WHERE state='running';
CREATE TRIGGER tool_task_changed AFTER UPDATE OF revision,archived,status ON tasks
WHEN NEW.revision<>OLD.revision OR NEW.archived OR NEW.status='done' BEGIN
 UPDATE tool_runs SET state='cancelled',updated=unixepoch()
 WHERE task=NEW.id AND state IN ('preview','running');
END;

ALTER TABLE dates ADD COLUMN uid TEXT;
CREATE UNIQUE INDEX calendar_uid ON dates(uid);
CREATE INDEX event_identity ON dates(day,time,title);
CREATE TABLE attachments(document INTEGER PRIMARY KEY REFERENCES docs(id) ON DELETE CASCADE,
 image TEXT NOT NULL) STRICT;
PRAGMA user_version=9;
