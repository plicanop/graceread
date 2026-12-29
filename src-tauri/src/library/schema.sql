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
  kind TEXT NOT NULL CHECK(kind IN ('test','ocr','composeFull','composeChapter')),
  document TEXT,
  page INTEGER CHECK(page IS NULL OR page > 0),
  intention TEXT CHECK(intention IS NULL OR length(intention) <= 2000),
  chapter_index INTEGER CHECK(chapter_index IS NULL OR chapter_index >= 0),
  first_page INTEGER CHECK(first_page IS NULL OR first_page > 0),
  page_count INTEGER CHECK(page_count IS NULL OR page_count > 0),
  state TEXT NOT NULL CHECK(state IN ('queued','sending','submitted','fetching','completed','uncertain','failed','cancelled')),
  version INTEGER NOT NULL CHECK(version >= 1),
  provider_job_id TEXT CHECK(provider_job_id IS NULL OR length(provider_job_id) > 0),
  error_code TEXT CHECK(error_code IS NULL OR error_code IN ('missingKey','keyring','invalidKey','denied','credits','rateLimited','offline','timeout','incomplete','invalidScope','busy','storage','unknownOutcome')),
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  CHECK(
    (kind = 'test' AND document IS NULL AND page IS NULL AND intention IS NULL AND chapter_index IS NULL AND first_page IS NULL AND page_count IS NULL)
    OR (kind = 'ocr' AND document IS NOT NULL AND page IS NOT NULL AND intention IS NULL AND chapter_index IS NULL AND first_page IS NULL AND page_count IS NULL)
    OR (kind = 'composeFull' AND document IS NOT NULL AND page IS NULL AND chapter_index IS NULL AND first_page IS NULL AND page_count IS NULL)
    OR (kind = 'composeChapter' AND document IS NOT NULL AND page IS NULL AND chapter_index IS NOT NULL AND first_page IS NOT NULL AND page_count IS NOT NULL)
  ),
  FOREIGN KEY (document, page) REFERENCES pages(document, page)
) STRICT;
CREATE UNIQUE INDEX jobs_one_active_ocr ON jobs(document, page)
  WHERE kind = 'ocr' AND state NOT IN ('completed','failed','cancelled');
CREATE UNIQUE INDEX jobs_one_active_composition ON jobs(document)
  WHERE kind IN ('composeFull','composeChapter') AND state NOT IN ('completed','failed','cancelled');
-- END jobs schema

-- BEGIN composition schema
CREATE TABLE composition_checkpoints (
  job_id TEXT PRIMARY KEY REFERENCES jobs(id),
  progress_version INTEGER NOT NULL CHECK(progress_version >= 1),
  progress_json TEXT NOT NULL CHECK(length(progress_json) <= 1048576),
  draft_json TEXT NOT NULL CHECK(length(draft_json) <= 4194304),
  updated_at INTEGER NOT NULL
) STRICT;

CREATE TABLE editions (
  id TEXT PRIMARY KEY CHECK(length(id) BETWEEN 1 AND 200),
  document TEXT NOT NULL REFERENCES documents(id),
  version INTEGER NOT NULL CHECK(version >= 1),
  scope_json TEXT NOT NULL CHECK(length(scope_json) <= 16384),
  title TEXT NOT NULL CHECK(length(title) <= 4096),
  blueprint_json TEXT NOT NULL CHECK(length(blueprint_json) <= 4194304),
  topology_svg TEXT NOT NULL CHECK(length(topology_svg) BETWEEN 1 AND 4194304),
  job_id TEXT NOT NULL REFERENCES jobs(id),
  created_at INTEGER NOT NULL,
  UNIQUE(document, version)
) STRICT;

CREATE TABLE primary_editions (
  document TEXT PRIMARY KEY REFERENCES documents(id),
  edition TEXT NOT NULL REFERENCES editions(id),
  updated_at INTEGER NOT NULL
) STRICT;

CREATE TABLE edition_evidence (
  edition TEXT NOT NULL REFERENCES editions(id),
  owner_kind TEXT NOT NULL CHECK(owner_kind IN ('node','claim','visual')),
  owner_id TEXT NOT NULL CHECK(length(owner_id) <= 200),
  ordinal INTEGER NOT NULL CHECK(ordinal >= 0),
  page INTEGER NOT NULL CHECK(page > 0),
  range_start INTEGER NOT NULL CHECK(range_start >= 0),
  range_end INTEGER NOT NULL CHECK(range_end >= range_start),
  quote TEXT NOT NULL CHECK(length(quote) <= 65536),
  PRIMARY KEY (edition, owner_kind, owner_id, ordinal)
) STRICT;

CREATE TABLE edition_assets (
  edition TEXT NOT NULL REFERENCES editions(id),
  id TEXT NOT NULL CHECK(length(id) BETWEEN 1 AND 200),
  ordinal INTEGER NOT NULL CHECK(ordinal >= 0),
  kind TEXT NOT NULL CHECK(kind IN ('sourceFigure','topology','table')),
  caption TEXT NOT NULL CHECK(length(caption) <= 65536),
  node_ids TEXT NOT NULL CHECK(length(node_ids) <= 65536),
  PRIMARY KEY (edition, id)
) STRICT;

CREATE TABLE edition_beats (
  edition TEXT NOT NULL REFERENCES editions(id),
  id TEXT NOT NULL CHECK(length(id) BETWEEN 1 AND 200),
  ordinal INTEGER NOT NULL CHECK(ordinal >= 0),
  prose TEXT NOT NULL CHECK(length(prose) <= 262144),
  claim_ids TEXT NOT NULL CHECK(length(claim_ids) <= 65536),
  visual_id TEXT CHECK(visual_id IS NULL OR length(visual_id) BETWEEN 1 AND 200),
  node_ids TEXT NOT NULL CHECK(length(node_ids) <= 65536),
  PRIMARY KEY (edition, id)
) STRICT;

CREATE INDEX editions_by_document ON editions(document, version DESC);
CREATE INDEX edition_evidence_by_edition ON edition_evidence(edition);

CREATE TRIGGER editions_immutable_update BEFORE UPDATE ON editions
BEGIN SELECT RAISE(ABORT, 'edition is immutable'); END;
CREATE TRIGGER editions_immutable_delete BEFORE DELETE ON editions
BEGIN SELECT RAISE(ABORT, 'edition is immutable'); END;
CREATE TRIGGER edition_evidence_immutable_update BEFORE UPDATE ON edition_evidence
BEGIN SELECT RAISE(ABORT, 'edition evidence is immutable'); END;
CREATE TRIGGER edition_evidence_immutable_delete BEFORE DELETE ON edition_evidence
BEGIN SELECT RAISE(ABORT, 'edition evidence is immutable'); END;
CREATE TRIGGER edition_assets_immutable_update BEFORE UPDATE ON edition_assets
BEGIN SELECT RAISE(ABORT, 'edition asset is immutable'); END;
CREATE TRIGGER edition_assets_immutable_delete BEFORE DELETE ON edition_assets
BEGIN SELECT RAISE(ABORT, 'edition asset is immutable'); END;
CREATE TRIGGER edition_beats_immutable_update BEFORE UPDATE ON edition_beats
BEGIN SELECT RAISE(ABORT, 'edition beat is immutable'); END;
CREATE TRIGGER edition_beats_immutable_delete BEFORE DELETE ON edition_beats
BEGIN SELECT RAISE(ABORT, 'edition beat is immutable'); END;
-- END composition schema

-- Shared by fresh schema 5 and the transactional 4 -> 5 migration.
CREATE TABLE edition_reading_state (
  edition TEXT PRIMARY KEY,
  beat_id TEXT NOT NULL,
  offset REAL NOT NULL CHECK(offset BETWEEN 0 AND 1),
  selected_node_id TEXT CHECK(length(selected_node_id) BETWEEN 1 AND 200),
  selected_edge_index INTEGER CHECK(selected_edge_index BETWEEN 0 AND 4294967295),
  expanded_beat_ids TEXT NOT NULL CHECK(
    length(CAST(expanded_beat_ids AS BLOB)) <= 16384 AND
    json_valid(expanded_beat_ids) AND json_type(expanded_beat_ids) = 'array'
  ),
  guidance_snoozed INTEGER NOT NULL CHECK(guidance_snoozed IN (0,1)),
  revision INTEGER NOT NULL CHECK(revision BETWEEN 1 AND 4294967295),
  CHECK(selected_node_id IS NULL OR selected_edge_index IS NULL),
  FOREIGN KEY (edition, beat_id) REFERENCES edition_beats(edition, id)
) STRICT;
PRAGMA user_version = 5;
