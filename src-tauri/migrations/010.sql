-- Independent of task completion, notification delivery and date acknowledgement.
ALTER TABLE tasks ADD COLUMN followup_paused INTEGER NOT NULL DEFAULT 0
    CHECK(followup_paused IN (0,1));
PRAGMA user_version=10;
