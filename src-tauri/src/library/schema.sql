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

-- BEGIN jobs schema
CREATE TABLE jobs (
  id TEXT PRIMARY KEY CHECK(length(id) BETWEEN 1 AND 200),
  kind TEXT NOT NULL CHECK(kind IN ('test','ocr')),
  document TEXT,
  page INTEGER CHECK(page IS NULL OR page > 0),
  state TEXT NOT NULL CHECK(state IN ('queued','sending','submitted','fetching','completed','uncertain','failed','cancelled')),
  version INTEGER NOT NULL CHECK(version >= 1),
  provider_job_id TEXT CHECK(provider_job_id IS NULL OR length(provider_job_id) > 0),
  error_code TEXT CHECK(error_code IS NULL OR error_code IN ('missingKey','keyring','invalidKey','denied','credits','rateLimited','offline','timeout','incomplete','invalidScope','busy','storage','unknownOutcome')),
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  CHECK(
    (kind = 'test' AND document IS NULL AND page IS NULL)
    OR (kind = 'ocr' AND document IS NOT NULL AND page IS NOT NULL)
  ),
  FOREIGN KEY (document, page) REFERENCES pages(document, page)
) STRICT;
CREATE UNIQUE INDEX jobs_one_active_ocr ON jobs(document, page)
  WHERE kind = 'ocr' AND state NOT IN ('completed','failed','cancelled');
-- END jobs schema
PRAGMA user_version = 3;
