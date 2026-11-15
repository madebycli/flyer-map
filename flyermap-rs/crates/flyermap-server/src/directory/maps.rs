//! The stored map data: parts named by their content, and which parts make up the map of a Gebiet's current outline.
use flyermap_host::{
    db::{decode, decode_one, stmt, Db, DbError, Param, Stmt},
    params,
};
use serde::{Deserialize, Serialize};

/// D1 holds at most about 1 MB in a row; a part is cut into pieces well below that.
const CHUNK_BYTES: usize = 512 * 1024;

/// One part of a Gebiet's map, as a device asks for it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartRef {
    pub part: u32,
    pub hash: String,
    pub total_bytes: u64,
}

#[derive(Deserialize)]
struct Stored {
    chunks: i64,
    total_bytes: i64,
}

#[derive(Deserialize)]
struct Chunk {
    bytes: Vec<u8>,
}

/// A part that was just built, and where it belongs.
#[derive(Clone, Copy)]
pub struct NewPart<'a> {
    pub aktion: &'a str,
    pub gebiet: &'a str,
    pub outline: &'a str,
    pub part: u32,
    pub parts: u32,
    pub hash: &'a str,
    pub bytes: &'a [u8],
    pub stats: &'a str,
    pub engine: &'a str,
}

/// The statements that store a part (nothing when a part with these bytes is already there) and point the Gebiet's outline at it.
pub fn store(p: &NewPart<'_>, now: u64) -> Vec<Stmt> {
    let NewPart { aktion, gebiet, outline, part, parts, hash, bytes, stats, engine } = *p;
    let mut out: Vec<Stmt> = bytes
        .chunks(CHUNK_BYTES)
        .enumerate()
        .map(|(i, chunk)| {
            stmt("INSERT OR IGNORE INTO map_chunks (hash, chunk, bytes) VALUES (?, ?, ?)", vec![hash.into(), i.into(), Param::Blob(chunk.to_vec())])
        })
        .collect();
    out.insert(
        0,
        stmt(
            "INSERT OR IGNORE INTO map_parts (hash, engine, total_bytes, chunks, stats, built_at) VALUES (?, ?, ?, ?, ?, ?)",
            params![hash, engine, bytes.len(), bytes.len().div_ceil(CHUNK_BYTES), stats, now],
        ),
    );
    out.push(stmt(
        "INSERT INTO gebiet_maps (aktion_id, gebiet_id, outline, part, parts, hash, built_at) VALUES (?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT (aktion_id, gebiet_id, outline, part) DO UPDATE SET hash = excluded.hash, parts = excluded.parts, built_at = excluded.built_at",
        params![aktion, gebiet, outline, part, parts, hash, now],
    ));
    out
}

/// The parts that are there for this outline, in order.
pub async fn parts_of<D: Db>(db: &D, aktion: &str, gebiet: &str, outline: &str) -> Result<Vec<PartRef>, DbError> {
    let sql = "SELECT g.part AS part, g.hash AS hash, p.total_bytes AS total_bytes FROM gebiet_maps g JOIN map_parts p ON p.hash = g.hash
               WHERE g.aktion_id = ? AND g.gebiet_id = ? AND g.outline = ? ORDER BY g.part";
    decode(db.all(&stmt(sql, params![aktion, gebiet, outline])).await?)
}

/// The bytes of a part; `None` when there is no such part or a piece is missing.
pub async fn bytes_of<D: Db>(db: &D, hash: &str) -> Result<Option<Vec<u8>>, DbError> {
    let Some(stored) = decode_one::<Stored>(db.first(&stmt("SELECT chunks, total_bytes FROM map_parts WHERE hash = ?", params![hash])).await?)? else {
        return Ok(None);
    };
    let rows: Vec<Chunk> = decode(db.all(&stmt("SELECT bytes FROM map_chunks WHERE hash = ? ORDER BY chunk", params![hash])).await?)?;
    let bytes: Vec<u8> = rows.into_iter().flat_map(|c| c.bytes).collect();
    Ok((bytes.len() as i64 == stored.total_bytes && stored.chunks > 0).then_some(bytes))
}

/// Claim the one request to the map data source of this minute for a part; `false` when someone asked less than `cooldown_ms` ago.
pub async fn claim<D: Db>(db: &D, aktion: &str, gebiet: &str, part: u32, now: u64, cooldown_ms: u64) -> Result<bool, DbError> {
    let sql = "INSERT INTO map_attempts (aktion_id, gebiet_id, part, at) VALUES (?, ?, ?, ?)
               ON CONFLICT (aktion_id, gebiet_id, part) DO UPDATE SET at = excluded.at WHERE map_attempts.at <= ?";
    Ok(db.batch(&[stmt(sql, params![aktion, gebiet, part, now, now.saturating_sub(cooldown_ms)])]).await?.first() == Some(&1))
}

/// Give the claim back (our own work failed after the data arrived): the next try may go at once.
pub async fn release<D: Db>(db: &D, aktion: &str, gebiet: &str, part: u32) -> Result<(), DbError> {
    db.batch(&[stmt("DELETE FROM map_attempts WHERE aktion_id = ? AND gebiet_id = ? AND part = ?", params![aktion, gebiet, part])]).await.map(|_| ())
}
