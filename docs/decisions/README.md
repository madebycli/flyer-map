# Architecture Decision Records

ADRs preserve decisions that would otherwise be lost across chats or future refactors.

Statuses:
- proposed
- accepted
- superseded
- rejected

Do not delete accepted historical decisions. Supersede them with a newer ADR when direction changes.

**Flyer Map 7:** [ADR-0040](ADR-0040-flyer-map-7-only.md): auf diesem Zweig liegt nur noch Flyer Map 7 (`fm/`, Plan 062). Die ADRs davor
beschreiben Version 5 (gilt auf `main`) und bleiben als Geschichte.

Decisions of version 5 (on `main`):
- `ADR-0012-prepared-offline-map-data.md`: M5.5 uses a bounded raw OSM subset package through the existing Worker, normalized to a versioned JSON/GeoJSON package and stored in browser IndexedDB.
- `ADR-0021-server-prepared-automatic-area-work.md`: a saved Distribution Area can atomically publish normal Street/House Tasks from bounded server-side OSM preparation; devices do not generate automatic work.
- `ADR-0020-collection-access-areas-runs.md`: First-Class Collection Access, Main/Child Areas and Runs use additive D1 persistence, Collection-only temporary access and the existing M5/MapLibre boundaries.
- `ADR-0022-no-legacy-snapshot-writes.md`: Nach M5 ist der Snapshot Read Model und lokaler Cache; normale Änderungen nutzen explizite Mutationen, der vollständige Snapshot-PUT ist mit 410 retired und Campaign-Create bleibt insert-only.

- [ADR-0031: StreetEngine compute placement](ADR-0031-street-engine-compute-placement.md): server-first recovery, measured operator alternative; preserves ADR-0027/0029.
