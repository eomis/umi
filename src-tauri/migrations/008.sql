CREATE TABLE jobs (
 id INTEGER PRIMARY KEY AUTOINCREMENT,
 task INTEGER NOT NULL REFERENCES tasks(id),
 input INTEGER NOT NULL UNIQUE REFERENCES comments(id),
 due INTEGER NOT NULL,
 agent TEXT NOT NULL,
 binding BLOB NOT NULL,
 state TEXT NOT NULL CHECK(state IN ('queued','running','prepared','paused','failed','interrupted','cancelled','succeeded')),
 attempt INTEGER NOT NULL DEFAULT 0,
 reason TEXT NOT NULL DEFAULT '',
 revision INTEGER,
 result TEXT,
 document INTEGER REFERENCES docs(id),
 updated INTEGER NOT NULL DEFAULT (unixepoch())
) STRICT;
CREATE INDEX jobs_due ON jobs(state,due,id);
CREATE INDEX jobs_task ON jobs(task,state);
CREATE TRIGGER jobs_close AFTER UPDATE OF archived,status ON tasks
WHEN NEW.archived=1 OR NEW.status='done' BEGIN
 UPDATE jobs SET state='cancelled',reason='事项已结束',result=NULL,updated=unixepoch()
 WHERE task=NEW.id AND state NOT IN ('succeeded','cancelled');
END;
PRAGMA user_version=8;
