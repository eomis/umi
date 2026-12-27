-- A reminder and the task edit that created it are a single reversible operation.
ALTER TABLE receipts ADD COLUMN prior_fields TEXT CHECK(prior_fields IS NULL OR json_valid(prior_fields));
ALTER TABLE receipts ADD COLUMN date_id INTEGER;
ALTER TABLE receipts ADD COLUMN date_stale INTEGER NOT NULL DEFAULT 0;
CREATE INDEX receipt_date ON receipts(date_id) WHERE date_id IS NOT NULL;
CREATE TRIGGER date_edit AFTER UPDATE ON dates BEGIN
 UPDATE receipts SET date_stale=1 WHERE date_id=OLD.id;
END;
CREATE TRIGGER date_remove AFTER DELETE ON dates BEGIN
 UPDATE receipts SET date_stale=1,date_id=NULL WHERE date_id=OLD.id;
END;
PRAGMA user_version=7;
