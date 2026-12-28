CREATE TABLE documents (
  id TEXT PRIMARY KEY CHECK(length(id) = 64),
  title TEXT NOT NULL,
  ir_version INTEGER NOT NULL,
  page_count INTEGER NOT NULL CHECK(page_count > 0),
  page INTEGER NOT NULL DEFAULT 1 CHECK(page BETWEEN 1 AND page_count),
  offset REAL NOT NULL DEFAULT 0 CHECK(offset BETWEEN 0 AND 1),
  opened INTEGER NOT NULL,
  format TEXT NOT NULL DEFAULT 'pdf' CHECK(format IN ('pdf','epub','markdown','html')),
  origin TEXT,
  revision TEXT,
  eligibility TEXT
) STRICT;

CREATE TABLE pages (
  document TEXT NOT NULL REFERENCES documents(id),
  page INTEGER NOT NULL CHECK(page > 0),
  baseline TEXT NOT NULL,
  text TEXT NOT NULL,
  transcription TEXT,
  PRIMARY KEY (document, page)
) STRICT;

CREATE TABLE notes (
  id INTEGER PRIMARY KEY,
  document TEXT NOT NULL,
  page INTEGER NOT NULL,
  start INTEGER,
  end INTEGER,
  quote TEXT NOT NULL,
  body TEXT NOT NULL,
  FOREIGN KEY (document, page) REFERENCES pages(document, page)
) STRICT;
CREATE INDEX notes_by_page ON notes(document, page, start);
PRAGMA user_version = 2;
