//! The map source (as v5): the raw data of a cell from the public Overpass service, which is shared and now and then down (502, 504, 429,
//! no answer). On such an answer the next mirror is asked, each with a time limit; an answer that came back only in part (a `remark` about
//! running out of time or memory) is refused like a failure, since a part would make streets and houses vanish. What each server said is
//! kept for the person (and the log): "overpass-api.de 502 · lz4.overpass-api.de Zeitüberschreitung".
use super::net;

/// The servers asked, in this order (v5's list).
pub const MIRRORS: [&str; 5] = [
    "https://overpass-api.de/api/interpreter",
    "https://lz4.overpass-api.de/api/interpreter",
    "https://overpass.private.coffee/api/interpreter",
    "https://overpass.kumi.systems/api/interpreter",
    "https://overpass.openstreetmap.fr/api/interpreter",
];

/// How long one server may take (ms); a dense cell takes some seconds.
pub const WAIT_MS: u32 = 45_000;

/// What one server said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said {
    Status(u16),
    TimedOut,
    NoAnswer,
    /// 200, but only a part of the data (the server ran out of time or memory).
    Partial,
}

/// Whether to ask the next server after this: a busy or broken server, or none, yes; a refusal of the question itself (400) would be the
/// same everywhere.
pub fn ask_next(said: &Said) -> bool {
    match said {
        Said::Status(s) => *s == 429 || *s >= 500,
        Said::TimedOut | Said::NoAnswer | Said::Partial => true,
    }
}

/// Did the server say it gave only part of the answer?
pub fn partial(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(4_096)];
    let tail = &bytes[bytes.len().saturating_sub(4_096)..];
    [head, tail].iter().any(|part| {
        let text = String::from_utf8_lossy(part).to_lowercase();
        text.contains("\"remark\"") && ["runtime error", "timed out", "timeout", "out of memory", "too many"].iter().any(|w| text.contains(w))
    })
}

pub fn host(url: &str) -> &str {
    url.split("://").nth(1).and_then(|r| r.split('/').next()).unwrap_or(url)
}

/// The words for what the servers said, for the person who has to decide what to do.
pub fn explain(tried: &[(String, Said)]) -> String {
    let one = |(h, s): &(String, Said)| match s {
        Said::Status(code) => format!("{h} {code}"),
        Said::TimedOut => format!("{h} Zeitüberschreitung"),
        Said::NoAnswer => format!("{h} keine Antwort"),
        Said::Partial => format!("{h} nur ein Teil"),
    };
    let all = tried.iter().map(one).collect::<Vec<_>>().join(" · ");
    match tried.last() {
        Some((_, Said::Status(code))) if *code < 500 && *code != 429 => format!("Die Kartendatenquelle lehnt die Anfrage ab ({all})."),
        Some(_) => format!("Die Kartendatenquelle ist gerade nicht erreichbar oder überlastet. Später noch einmal ({all})."),
        None => "Keine Kartendatenquelle.".to_string(),
    }
}

/// The raw data for an Overpass query: the first good answer of the mirrors. `asking` hears which server is asked now.
pub async fn fetch(query: &str, asking: impl Fn(&str)) -> Result<Vec<u8>, String> {
    let body = format!("data={}", js_sys::encode_uri_component(query));
    let mut tried: Vec<(String, Said)> = Vec::new();
    for url in MIRRORS {
        asking(host(url));
        let said = match net::source(url, body.clone(), WAIT_MS).await {
            Ok((200, bytes)) if !partial(&bytes) => return Ok(bytes),
            Ok((200, _)) => Said::Partial,
            Ok((status, _)) => Said::Status(status),
            Err(net::Failed::TimedOut) => Said::TimedOut,
            Err(net::Failed::Other) => Said::NoAnswer,
        };
        let next = ask_next(&said);
        tried.push((host(url).to_string(), said));
        if !next {
            break;
        }
    }
    let text = explain(&tried);
    fm_diag::count("map.source.failed", 1);
    fm_diag::emit(fm_diag::Level::Warn, "map", Some("map.source.failed"), "Kartendatenquelle nicht erreichbar", &[("tried", tried.len().into())]);
    Err(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_busy_or_broken_server_hands_on_to_the_next_a_refusal_does_not() {
        assert!(ask_next(&Said::Status(502)) && ask_next(&Said::Status(504)) && ask_next(&Said::Status(429)));
        assert!(ask_next(&Said::TimedOut) && ask_next(&Said::NoAnswer) && ask_next(&Said::Partial));
        assert!(!ask_next(&Said::Status(400)) && !ask_next(&Said::Status(403)));
    }

    #[test]
    fn an_answer_cut_short_is_seen() {
        let cut = br#"{"version":0.6,"elements":[],"remark":"runtime error: Query timed out in \"query\" at line 1 after 26 seconds."}"#;
        assert!(partial(cut));
        assert!(!partial(br#"{"version":0.6,"elements":[{"type":"way","id":1}]}"#));
        assert!(!partial(br#"{"elements":[],"tags":{"name":"Timeout-Weg"}}"#), "a word in the data is not a remark");
    }

    #[test]
    fn the_person_is_told_what_each_server_said() {
        let tried = vec![("overpass-api.de".to_string(), Said::Status(502)), ("lz4.overpass-api.de".to_string(), Said::TimedOut)];
        assert_eq!(
            explain(&tried),
            "Die Kartendatenquelle ist gerade nicht erreichbar oder überlastet. Später noch einmal (overpass-api.de 502 · lz4.overpass-api.de Zeitüberschreitung)."
        );
        assert!(explain(&[("a".into(), Said::Status(400))]).starts_with("Die Kartendatenquelle lehnt"));
        assert_eq!(host("https://overpass.kumi.systems/api/interpreter"), "overpass.kumi.systems");
    }
}
