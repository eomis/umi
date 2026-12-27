CREATE TABLE messages (
  id INTEGER PRIMARY KEY,
  role TEXT NOT NULL CHECK(role IN ('user','assistant')),
  body TEXT NOT NULL CHECK(length(trim(body)) BETWEEN 1 AND 64000),
  created INTEGER NOT NULL DEFAULT (unixepoch())
) STRICT;
CREATE TABLE tasks (
  id INTEGER PRIMARY KEY,
  title TEXT NOT NULL CHECK(length(trim(title)) BETWEEN 1 AND 180),
  status TEXT NOT NULL CHECK(status IN ('mine','active','waiting','done')),
  revision INTEGER NOT NULL DEFAULT 1,
  source INTEGER UNIQUE REFERENCES messages(id),
  updated INTEGER NOT NULL DEFAULT (unixepoch())
) STRICT;
CREATE TABLE comments (
  id INTEGER PRIMARY KEY,
  task INTEGER NOT NULL REFERENCES tasks(id),
  body TEXT NOT NULL CHECK(length(trim(body)) BETWEEN 1 AND 8000),
  created INTEGER NOT NULL DEFAULT (unixepoch())
) STRICT;
CREATE INDEX task_comments ON comments(task,id);
CREATE TABLE history (
  id INTEGER PRIMARY KEY,
  task INTEGER NOT NULL REFERENCES tasks(id),
  revision INTEGER NOT NULL,
  title TEXT NOT NULL,
  status TEXT NOT NULL,
  changed INTEGER NOT NULL DEFAULT (unixepoch()),
  UNIQUE(task,revision)
) STRICT;
PRAGMA user_version=1;
