//! Pieces of map in Workers KV (Plan 062 §5; R2 needs a payment method on the account, KV does not): `GET /v7/pieces/<name>` for anyone
//! who can name one (the bytes are their name, so they can be kept for good), `PUT` for a signed-in person who may draw somewhere.
//!
//! The edge checks right, size, name (SHA-256 of the bytes) and that the bytes begin like a piece of this format; it does not read the
//! whole piece: a dense cell is 2 MB of JSON, more than the 10 ms of CPU a request has on the free plan. Every device reads and checks a
//! piece in full when it loads one, so bytes that only look like a piece harm no one but who uploaded them. Nothing is derived here.
use flyermap_host::{db::Db, http::request::Request};
use fm_directory::{auth, env::Env};
use fm_domain::map::is_name;
use fm_maps::{name_of, FORMAT};
use fm_rights::Role;
use worker::{kv::KvStore, Response, Result};

/// A piece is never larger than this (a dense cell is about 2 MB).
const MAX_BYTES: usize = 8 * 1024 * 1024;

/// `Some(name)` for a path under `/v7/pieces/`.
pub fn name_in(path: &str) -> Option<&str> {
    path.strip_prefix("/v7/pieces/").filter(|n| is_name(n))
}

fn kv_failed(e: worker::kv::KvError) -> worker::Error {
    worker::Error::RustError(format!("kv: {e:?}"))
}

/// Do the bytes begin as a piece of this format does (`{"v":1,`)? The fields are written in a fixed order.
pub fn looks_like_piece(bytes: &[u8]) -> bool {
    bytes.starts_with(format!("{{\"v\":{FORMAT},").as_bytes())
}

pub async fn get(store: &KvStore, name: &str) -> Result<Response> {
    let Some(bytes) = store.get(name).bytes().await.map_err(kv_failed)? else { return Response::error("not found", 404) };
    let mut response = Response::from_bytes(bytes)?;
    response.headers_mut().set("content-type", "application/json")?;
    response.headers_mut().set("cache-control", "public, max-age=31536000, immutable")?;
    Ok(response)
}

pub async fn put<D: Db>(store: &KvStore, db: &D, env: &Env, request: &Request, name: &str) -> Result<Response> {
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
    if !looks_like_piece(&request.body) || name_of(&request.body) != name {
        return Response::error("not a piece of that name", 422);
    }
    // the same bytes again cost nothing: writes are what the free plan counts most tightly, so a piece that is there is not written twice
    if store.get(name).bytes().await.map_err(kv_failed)?.is_none() {
        store.put_bytes(name, &request.body).map_err(kv_failed)?.execute().await.map_err(kv_failed)?;
        return Response::empty().map(|r| r.with_status(201));
    }
    Response::empty().map(|r| r.with_status(200))
}
