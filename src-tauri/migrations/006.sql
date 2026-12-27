ALTER TABLE memory_clock ADD COLUMN learning INTEGER NOT NULL DEFAULT 1 CHECK(learning IN (0,1));
ALTER TABLE memories ADD COLUMN evidence TEXT NOT NULL DEFAULT '[]' CHECK(json_valid(evidence));

-- A provisional observation is never a retrieval candidate or part of FTS.
CREATE TABLE observations (
  message INTEGER PRIMARY KEY REFERENCES messages(id),
  signature TEXT NOT NULL,
  body TEXT NOT NULL,
  category TEXT NOT NULL CHECK(category IN ('user','memory')),
  day TEXT NOT NULL,
  UNIQUE(category,signature,day)
) STRICT;

-- Retire all contributing messages when a derived memory changes.
CREATE TRIGGER evidence_changed AFTER UPDATE ON memories BEGIN
  INSERT OR IGNORE INTO retired_sources SELECT value FROM json_each(OLD.evidence);
END;
CREATE TRIGGER evidence_deleted AFTER DELETE ON memories BEGIN
  INSERT OR IGNORE INTO retired_sources SELECT value FROM json_each(OLD.evidence);
END;
PRAGMA user_version=6;
