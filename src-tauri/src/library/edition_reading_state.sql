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
