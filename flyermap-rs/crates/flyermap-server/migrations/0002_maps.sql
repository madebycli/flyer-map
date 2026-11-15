-- Map data of the Gebiete (Plan 061 §4, §6). A part is named by the hash of its bytes, so the same data is stored once and never changes; a Gebiet
-- points at the parts of its current outline. The bytes are what a device's engine reads (gzip of the cleaned map data of one part).

CREATE TABLE map_parts (
  hash TEXT PRIMARY KEY,
  engine TEXT NOT NULL,
  total_bytes INTEGER NOT NULL,
  chunks INTEGER NOT NULL,
  stats TEXT NOT NULL,
  built_at INTEGER NOT NULL
);

CREATE TABLE map_chunks (
  hash TEXT NOT NULL REFERENCES map_parts(hash),
  chunk INTEGER NOT NULL,
  bytes BLOB NOT NULL,
  PRIMARY KEY (hash, chunk)
);

-- `outline` is the hash of the Gebiet's ring and the engine version: a new outline (or engine) needs new parts.
CREATE TABLE gebiet_maps (
  aktion_id TEXT NOT NULL,
  gebiet_id TEXT NOT NULL,
  outline TEXT NOT NULL,
  part INTEGER NOT NULL,
  parts INTEGER NOT NULL,
  hash TEXT NOT NULL REFERENCES map_parts(hash),
  built_at INTEGER NOT NULL,
  PRIMARY KEY (aktion_id, gebiet_id, outline, part)
);

-- One request to the map data source per part per minute, whoever asks.
CREATE TABLE map_attempts (
  aktion_id TEXT NOT NULL,
  gebiet_id TEXT NOT NULL,
  part INTEGER NOT NULL,
  at INTEGER NOT NULL,
  PRIMARY KEY (aktion_id, gebiet_id, part)
);
