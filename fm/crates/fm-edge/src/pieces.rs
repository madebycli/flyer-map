//! Pieces of map in R2 (Plan 062 §5): `GET /v7/pieces/<name>` for anyone who can name one (the bytes are their name, so they can be kept
//! for good), `PUT` for a signed-in person who may draw somewhere. The edge checks only right, size and name: the piece must be what its name
//! says and readable as a piece. It never derives anything (its 10 ms would not do).
use flyermap_host::{db::Db, http::request::Request};
use flyermap_server::{auth, env::Env};
use fm_domain::map::is_name;
use fm_maps::{name_of, Piece};
use fm_rights::Role;
use worker::{Bucket, Response, Result};

/// A piece is never larger than this (a dense cell is about 2 MB).
const MAX_BYTES: usize = 8 * 1024 * 1024;

/// `Some(name)` for a path under `/v7/pieces/`.
pub fn name_in(path: &str) -> Option<&str> {
    path.strip_prefix("/v7/pieces/").filter(|n| is_name(n))
}

pub async fn get(bucket: &Bucket, name: &str) -> Result<Response> {
    let Some(object) = bucket.get(name).execute().await? else { return Response::error("not found", 404) };
    let Some(body) = object.body() else { return Response::error("not found", 404) };
    let mut response = Response::from_bytes(body.bytes().await?)?;
    response.headers_mut().set("content-type", "application/json")?;
    response.headers_mut().set("cache-control", "public, max-age=31536000, immutable")?;
    Ok(response)
}

pub async fn put<D: Db>(bucket: &Bucket, db: &D, env: &Env, request: &Request, name: &str) -> Result<Response> {
    let caller = match auth::resolve(db, env, request).await {
        Ok(Some(c)) => c,
        Ok(None) => return Response::error("sign in first", 401),
        Err(_) => return Response::error("the directory does not answer", 503),
    };
    let now = env.now();
    if !caller.access.active(now).any(|g| matches!(g.role, Role::Owner | Role::Admin | Role::Lead)) {
        return Response::error("only who may draw a Gebiet uploads its map", 403);
    }
    if request.body.len() > MAX_BYTES {
        return Response::error("too large", 413);
    }
    if name_of(&request.body) != name || Piece::read(&request.body, name).is_err() {
        return Response::error("not a piece of that name", 422);
    }
    // the same bytes again cost nothing: R2 counts a write, so a piece that is there is not written twice
    if bucket.head(name).await?.is_none() {
        bucket.put(name, request.body.clone()).execute().await?;
        return Response::empty().map(|r| r.with_status(201));
    }
    Response::empty().map(|r| r.with_status(200))
}
