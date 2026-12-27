ALTER TABLE memories ADD COLUMN usage TEXT NOT NULL DEFAULT 'relevant'
  CHECK (usage IN ('always','relevant','paused'));
-- Derived index, no second copy of the original body. The owner writes it in the same transaction.
CREATE VIRTUAL TABLE memory_terms USING fts5(terms,content='',contentless_delete=1);
CREATE TRIGGER forget_terms AFTER DELETE ON memories BEGIN
 DELETE FROM memory_terms WHERE rowid=OLD.id;
END;
PRAGMA user_version=4;
