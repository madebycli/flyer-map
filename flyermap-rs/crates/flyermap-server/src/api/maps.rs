//! The map data of a Gebiet, at the edge. The outline comes from the Akteur (the one place that knows it), as the caller may see it; the rights are
//! asked of `decide` about that Gebiet: reading its map needs the right to read the Gebiet, building it (a request to the map data source) the right
//! to mark in it.
//!
//! - `GET /v6/aktionen/:a/gebiete/:g/map`: which parts the map has, and which of them are there.
//! - `POST /v6/aktionen/:a/gebiete/:g/map?part=N`: build part N (one request each, so a big Gebiet never runs into the Worker's time limit).
//! - `GET /v6/maps/:hash`: the bytes of a part. Named by their content: they never change and are cached for ever.
use super::{akteur::authorize, Ctx};
use crate::{
    akteur::{link::HEADER, Akteure},
    directory::maps::{self, NewPart},
    error::{fail, Code, Done, Failure},
    maps::{build, outline_of, plan_of},
};
use flyermap_host::{
    db::Db,
    http::{request::Request, response::Response},
};
use flyermap_identity::{decide, Action, AktionId, OrgId, Resource};
use flyermap_pack::{PackPlan, ENGINE_VERSION};
use flyermap_protocol::{Gebiet, Snapshot};
use serde_json::json;

/// One request to the map data source per part per minute.
const COOLDOWN_MS: u64 = 60_000;

struct Found {
    aktion: String,
    gebiet: Gebiet,
    resource: Resource,
}

/// The Gebiet as the Akteur shows it to this caller; `not_found` when the caller may not see it.
async fn gebiet_of<D: Db, A: Akteure>(c: &Ctx<'_, D>, akteure: &A, aktion: &str, gebiet: &str) -> Done<Found> {
    let (row, link) = authorize(c, aktion).await?;
    let request = Request::new("GET", "https://akteur.internal/snapshot").with_header(HEADER, &link.encode());
    let answer = akteure.call(&row.id, request).await.map_err(|cause| Failure {
        code: Code::Unavailable,
        detail: "the Aktion does not answer".into(),
        cause: Some(cause),
    })?;
    let snapshot: Snapshot = serde_json::from_slice(&answer.body).map_err(|_| fail(Code::NotFound, "not found"))?;
    let found = snapshot.gebiete.into_iter().find(|g| g.id.as_str() == gebiet).ok_or_else(|| fail(Code::NotFound, "not found"))?;
    let resource = Resource::gebiet(&OrgId::new(&row.org_id), &AktionId::new(&row.id), &found.id, found.art, found.gruppe.as_ref());
    Ok(Found { aktion: row.id, gebiet: found, resource })
}

fn allow<D: Db>(c: &Ctx<'_, D>, action: Action, found: &Found) -> Done<()> {
    let me = c.me()?;
    if decide(&me.access, c.now(), action, &found.resource).is_allowed() {
        return Ok(());
    }
    // a caller who sees the outline but may not read the Gebiet learns no more than that
    Err(fail(Code::Forbidden, "not allowed"))
}

async fn status<D: Db>(c: &Ctx<'_, D>, found: &Found, outline: &str, planned: &PackPlan) -> Done {
    let ready = maps::parts_of(c.db, &found.aktion, found.gebiet.id.as_str(), outline).await?;
    let parts = planned.parts.len();
    Ok(Response::json(200, &json!({ "outline": outline, "engine": ENGINE_VERSION, "parts": parts, "complete": ready.len() == parts, "ready": ready })))
}

pub async fn get<D: Db, A: Akteure>(c: &Ctx<'_, D>, akteure: &A, aktion: &str, gebiet: &str) -> Done {
    let found = gebiet_of(c, akteure, aktion, gebiet).await?;
    allow(c, Action::Read, &found)?;
    let planned = plan_of(&found.gebiet.ring)?;
    status(c, &found, &outline_of(&found.gebiet.ring), &planned).await
}

pub async fn build_part<D: Db, A: Akteure>(c: &Ctx<'_, D>, akteure: &A, aktion: &str, gebiet: &str) -> Done {
    let found = gebiet_of(c, akteure, aktion, gebiet).await?;
    allow(c, Action::Mark, &found)?;
    let planned = plan_of(&found.gebiet.ring)?;
    let index = match c.request.query("part") {
        None if planned.single => 0,
        Some(n) => n.parse::<usize>().map_err(|_| fail(Code::InvalidRequest, "part is not a number"))?,
        None => return Err(fail(Code::InvalidRequest, "this Gebiet has several parts: name one")),
    };
    let part = planned.parts.get(index).ok_or_else(|| fail(Code::InvalidRequest, "no such part"))?;
    let outline = outline_of(&found.gebiet.ring);
    let gebiet_id = found.gebiet.id.as_str();
    if maps::parts_of(c.db, &found.aktion, gebiet_id, &outline).await?.iter().any(|p| p.part as usize == index) {
        return status(c, &found, &outline, &planned).await;
    }
    let index = index as u32;
    if !maps::claim(c.db, &found.aktion, gebiet_id, index, c.now(), COOLDOWN_MS).await? {
        return Err(fail(Code::RateLimited, "this part was asked for less than a minute ago"));
    }
    // when the source fails the minute stands, so that a failing source is not asked again and again
    let built = build(&c.env.fetch, c.env.config.overpass_url.as_deref(), &planned, part).await?;
    let new = NewPart {
        aktion: &found.aktion,
        gebiet: gebiet_id,
        outline: &outline,
        part: index,
        parts: planned.parts.len() as u32,
        hash: &built.hash,
        bytes: &built.bytes,
        stats: &built.stats,
        engine: ENGINE_VERSION,
    };
    if let Err(e) = c.db.batch(&maps::store(&new, c.now())).await {
        // our own work failed after the data arrived: the next try may go at once
        maps::release(c.db, &found.aktion, gebiet_id, index).await?;
        return Err(e.into());
    }
    status(c, &found, &outline, &planned).await
}

/// The bytes of a part. Anyone signed in may fetch a part whose name they know: the name is the hash of the content, so it cannot be guessed, and the
/// data is public map data cut to a box.
pub async fn part_bytes<D: Db>(c: &Ctx<'_, D>, hash: &str) -> Done {
    c.me()?;
    let bytes = maps::bytes_of(c.db, hash).await?.ok_or_else(|| fail(Code::NotFound, "not found"))?;
    Ok(Response {
        status: 200,
        headers: vec![
            ("content-type".into(), "application/gzip".into()),
            ("cache-control".into(), "private, max-age=31536000, immutable".into()),
            ("etag".into(), format!("\"{hash}\"")),
        ],
        body: bytes,
    })
}
