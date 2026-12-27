-- lane 0 is the global conversation. Other lanes use the task id.
CREATE TABLE runs (
  id INTEGER PRIMARY KEY,
  lane INTEGER NOT NULL CHECK(lane>=0),
  input INTEGER NOT NULL,
  attempt INTEGER NOT NULL DEFAULT 0,
  state TEXT NOT NULL CHECK(state IN ('queued','running','failed','interrupted','stopped','obsolete','succeeded')),
  stage TEXT NOT NULL DEFAULT '等待处理',
  source TEXT NOT NULL DEFAULT '',
  updated INTEGER NOT NULL DEFAULT (unixepoch()),
  UNIQUE(lane,input)
) STRICT;
CREATE INDEX unfinished_runs ON runs(state,updated);
CREATE TABLE retired_sources(message INTEGER PRIMARY KEY REFERENCES messages(id)) STRICT;
CREATE TABLE memory_clock(id INTEGER PRIMARY KEY CHECK(id=1),version INTEGER NOT NULL) STRICT;
INSERT INTO memory_clock VALUES(1,0);
CREATE TRIGGER memory_edited AFTER UPDATE ON memories BEGIN
  INSERT OR IGNORE INTO retired_sources SELECT OLD.message WHERE OLD.message IS NOT NULL;
  UPDATE memory_clock SET version=version+1;
END;
CREATE TRIGGER memory_deleted AFTER DELETE ON memories BEGIN
  INSERT OR IGNORE INTO retired_sources SELECT OLD.message WHERE OLD.message IS NOT NULL;
  UPDATE memory_clock SET version=version+1;
END;
ALTER TABLE dates ADD COLUMN acknowledged INTEGER NOT NULL DEFAULT 0;
CREATE TRIGGER moved_date AFTER UPDATE OF day,time,kind,title,task ON dates
WHEN OLD.day<>NEW.day OR OLD.time<>NEW.time OR OLD.kind<>NEW.kind OR OLD.title<>NEW.title OR OLD.task IS NOT NEW.task
BEGIN UPDATE dates SET acknowledged=0 WHERE id=NEW.id; END;
PRAGMA user_version=3;
