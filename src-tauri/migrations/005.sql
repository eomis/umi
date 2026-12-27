-- Previous versions captured personal preferences only.
ALTER TABLE memories ADD COLUMN category TEXT NOT NULL DEFAULT 'user'
  CHECK (category IN ('user','memory'));
PRAGMA user_version=5;
