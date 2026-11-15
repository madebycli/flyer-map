//! The map data of a Gebiet: which parts it needs (one for a small Gebiet, a grid for a big one), and how one part is fetched from the map data
//! source, cleaned and named. Each part is named by the hash of its bytes, so the same data is stored once, never changes and can be cached for ever.
//! The bytes are what the engine on a device reads (`flyermap_pack::encode`), so the app needs nothing new to draw them.
use crate::error::{fail, Code, Failure};
use flyermap_host::upstream::{Failure as Net, Fetch, Outgoing};
use flyermap_pack::{encode, normalize, overpass_query, plan, LngLat, PackPart, PackPlan, ENGINE_VERSION};
use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use serde_json::Value;
use sha2::{Digest, Sha256};

/// Public interpreters, tried in turn when no source is configured.
const MIRRORS: [&str; 3] =
    ["https://overpass-api.de/api/interpreter", "https://lz4.overpass-api.de/api/interpreter", "https://overpass.kumi.systems/api/interpreter"];
/// An answer larger than this is refused before it is parsed (the Worker has 128 MB).
const MAX_ANSWER_CHARS: usize = 48 * 1024 * 1024;
const COMPONENT: &AsciiSet =
    &NON_ALPHANUMERIC.remove(b'-').remove(b'_').remove(b'.').remove(b'!').remove(b'~').remove(b'*').remove(b'\'').remove(b'(').remove(b')');

fn hex32(digest: &[u8]) -> String {
    digest.iter().take(16).map(|b| format!("{b:02x}")).collect()
}

/// The name of a Gebiet's map: its ring and the engine version (a new outline or engine needs new parts).
pub fn outline_of(ring: &[LngLat]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(ENGINE_VERSION.as_bytes());
    for [x, y] in ring {
        hasher.update(x.to_le_bytes());
        hasher.update(y.to_le_bytes());
    }
    hex32(&hasher.finalize())
}

/// The name of a part: the hash of its bytes.
pub fn name_of(bytes: &[u8]) -> String {
    hex32(&Sha256::digest(bytes))
}

pub fn plan_of(ring: &[LngLat]) -> Result<PackPlan, Failure> {
    let planned = plan(ring);
    if planned.too_large {
        return Err(fail(Code::TooLarge, "the Gebiet needs too many map parts"));
    }
    Ok(planned)
}

/// A part, ready to store.
pub struct Built {
    pub bytes: Vec<u8>,
    pub hash: String,
    pub stats: String,
}

fn unavailable(what: String) -> Failure {
    Failure { code: Code::Unavailable, detail: "the map data source does not answer".into(), cause: Some(what) }
}

/// One question to the map data source, tried at each interpreter until one answers. A refusal that is not about load ends the search.
async fn ask(fetch: &Fetch, source: Option<&str>, query: &str) -> Result<String, Failure> {
    let urls: Vec<&str> = source.map_or_else(|| MIRRORS.to_vec(), |s| vec![s]);
    let mut tried = Vec::new();
    for url in urls {
        let out = Outgoing {
            url: url.to_string(),
            headers: vec![
                ("content-type".into(), "application/x-www-form-urlencoded".into()),
                ("user-agent".into(), "verteil-flyer/6 (flyer distribution field tool)".into()),
            ],
            body: format!("data={}", utf8_percent_encode(query, COMPONENT)),
        };
        match fetch(out).await {
            Ok(answer) if (200..300).contains(&answer.status) => return Ok(answer.body),
            Ok(answer) => {
                tried.push(format!("{} {}", url, answer.status));
                if answer.status != 429 && answer.status < 500 {
                    break;
                }
            }
            Err(Net::Timeout) => tried.push(format!("{url} timeout")),
            Err(Net::Unreachable) => tried.push(format!("{url} unreachable")),
        }
    }
    Err(unavailable(tried.join(", ")))
}

/// The source said it gave up halfway (it answers 200 with a remark then).
fn incomplete(answer: &Value) -> bool {
    answer.get("remark").and_then(Value::as_str).is_some_and(|r| {
        let r = r.to_lowercase();
        ["runtime error", "timed out", "timeout", "out of memory", "too many"].iter().any(|w| r.contains(w))
    })
}

/// Fetch, clean and name one part. A small Gebiet without a street or a building is most likely drawn in the wrong place, and is refused; a part
/// of a big one may be empty (water, fields).
pub async fn build(fetch: &Fetch, source: Option<&str>, planned: &PackPlan, part: &PackPart) -> Result<Built, Failure> {
    let text = ask(fetch, source, &overpass_query(&part.bbox)).await?;
    if text.len() > MAX_ANSWER_CHARS {
        return Err(fail(Code::TooLarge, "the map data of this part is too large"));
    }
    let answer: Value = serde_json::from_str(&text).map_err(|_| unavailable("the map data source answered something that is not JSON".into()))?;
    if incomplete(&answer) {
        return Err(unavailable("the map data source gave up halfway".into()));
    }
    let (raw, stats) = normalize(&answer).map_err(|_| unavailable("the map data source answered an unexpected shape".into()))?;
    if planned.single && raw.ways.is_empty() && raw.buildings.is_empty() {
        return Err(fail(Code::Conflict, "there are no streets or buildings in this Gebiet"));
    }
    let bytes = encode(&raw);
    Ok(Built { hash: name_of(&bytes), stats: serde_json::to_string(&stats).unwrap_or_default(), bytes })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_outline_is_named_by_its_ring_and_the_same_ring_has_the_same_name() {
        let ring = [[13.0, 51.0], [13.01, 51.0], [13.01, 51.01], [13.0, 51.0]];
        assert_eq!(outline_of(&ring), outline_of(&ring));
        assert_ne!(outline_of(&ring), outline_of(&[[13.0, 51.0], [13.02, 51.0], [13.01, 51.01], [13.0, 51.0]]));
        assert_eq!(outline_of(&ring).len(), 32);
        assert_ne!(name_of(b"a"), name_of(b"b"));
    }
}
