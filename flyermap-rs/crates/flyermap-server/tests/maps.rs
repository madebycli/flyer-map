//! The map data of a Gebiet through the real edge and Akteur: who may read and build it, that a part is fetched once and named by its content, and
//! what happens when the map data source fails.
mod support;
use serde_json::{json, Value};
use support::{aktion::*, *};

/// A street with a house at it, inside the Gebiet `n1` of the cast (13.0..13.005, 51.0..51.005).
fn overpass() -> String {
    json!({ "elements": [
        { "type": "way", "id": 1, "tags": { "highway": "residential", "name": "Hauptstraße" },
          "nodes": [11, 12], "geometry": [{ "lon": 13.001, "lat": 51.002 }, { "lon": 13.004, "lat": 51.002 }] },
        { "type": "way", "id": 2, "tags": { "building": "house", "addr:housenumber": "1", "addr:street": "Hauptstraße" },
          "geometry": [{ "lon": 13.002, "lat": 51.0022 }, { "lon": 13.0022, "lat": 51.0022 }, { "lon": 13.0022, "lat": 51.0024 }, { "lon": 13.002, "lat": 51.0024 }, { "lon": 13.002, "lat": 51.0022 }] }
    ] })
    .to_string()
}

fn map_path(s: &Setup, gebiet: &str) -> String {
    format!("/v6/aktionen/{}/gebiete/{gebiet}/map", s.aktion)
}

fn build(s: &Setup, cookie: &str, gebiet: &str) -> Reply {
    s.w.post(&map_path(s, gebiet), json!({}), Some(cookie))
}

#[test]
fn a_member_builds_the_map_of_the_own_gebiet_once_and_reads_it_by_its_name() {
    let s = setup();
    let nord = member_of(&s, "nord");
    let before = s.w.get(&map_path(&s, "n1"), &nord);
    assert_eq!(before.status, 200, "{:?}", before.json);
    assert_eq!((before.json["parts"].as_u64(), before.json["complete"].as_bool()), (Some(1), Some(false)), "a small Gebiet is one part, not built yet");
    s.w.source.borrow_mut().answers.push((200, overpass()));
    let built = build(&s, &nord, "n1");
    assert_eq!(built.status, 200, "{:?}", built.json);
    assert_eq!(built.json["complete"], true);
    let part = &built.json["ready"][0];
    let hash = part["hash"].as_str().unwrap().to_string();
    assert_eq!(hash.len(), 32);
    assert!(s.w.source.borrow().asked[0].contains("data="), "the source was asked with a query");
    // the bytes come back by their name, are what the engine reads, and are cached for ever
    let request = flyermap_host::http::request::Request::new("GET", &format!("{ORIGIN}/v6/maps/{hash}")).with_header("cookie", &nord);
    let response = futures::executor::block_on(s.w.app.handle(&request)).unwrap();
    assert_eq!(response.status, 200);
    assert_eq!(response.body.len() as u64, part["total_bytes"].as_u64().unwrap());
    assert_eq!(response.header("cache-control"), Some("private, max-age=31536000, immutable"));
    let raw = flyermap_pack::decode(&response.body).expect("a pack the engine reads");
    assert_eq!((raw["ways"].as_array().map(Vec::len), raw["buildings"].as_array().map(Vec::len)), (Some(1), Some(1)));
    // built already: asking again does not ask the source again
    let again = build(&s, &nord, "n1");
    assert_eq!((again.status, s.w.source.borrow().asked.len()), (200, 1));
}

#[test]
fn rights_decide_who_reads_and_who_builds() {
    let s = setup();
    let (nord, sued) = (member_of(&s, "nord"), member_of(&s, "sued"));
    let viewer = s.w.guest(&s.owner, "viewer", json!({ "kind": "aktion", "org": s.org, "aktion": s.aktion }));
    let (stranger, _) = s.w.organisation("emil");
    assert_eq!(s.w.get(&map_path(&s, "n1"), &stranger).code(), "not_found", "a stranger learns nothing");
    assert_eq!(build(&s, &viewer, "n1").code(), "forbidden", "a viewer reads but does not make the source work");
    assert_eq!(s.w.get(&map_path(&s, "n1"), &viewer).status, 200);
    let other = build(&s, &sued, "n1");
    assert!(matches!(other.code(), "forbidden" | "not_found"), "the other Gruppe does not build our map: {:?}", other.json);
    assert_eq!(s.w.get(&map_path(&s, "nope"), &nord).code(), "not_found");
    assert!(s.w.source.borrow().asked.is_empty(), "none of this reached the source");
    let no_session = s.w.get(&format!("/v6/maps/{}", "0".repeat(32)), "");
    assert_eq!(no_session.status, 401);
    assert_eq!(s.w.get(&format!("/v6/maps/{}", "0".repeat(32)), &nord).code(), "not_found");
}

#[test]
fn a_failing_source_is_not_asked_again_within_the_minute_and_an_empty_gebiet_is_refused() {
    let s = setup();
    let nord = member_of(&s, "nord");
    let down = build(&s, &nord, "n1");
    assert_eq!((down.status, down.code()), (503, "unavailable"), "{:?}", down.json);
    assert!(!down.json.to_string().contains("unreachable"), "what failed is for the log");
    assert_eq!(build(&s, &nord, "n1").code(), "rate_limited", "the minute stands");
    assert_eq!(s.w.source.borrow().asked.len(), 3, "each mirror once, then no more");
    s.w.advance(60_000);
    s.w.source.borrow_mut().answers.push((200, json!({ "elements": [] }).to_string()));
    let empty = build(&s, &nord, "n1");
    assert_eq!(empty.code(), "conflict", "no street and no building: drawn in the wrong place");
    s.w.advance(60_000);
    s.w.source.borrow_mut().answers.push((200, json!({ "elements": [], "remark": "runtime error: Query timed out" }).to_string()));
    assert_eq!(build(&s, &nord, "n1").code(), "unavailable", "a source that gave up halfway is no answer");
}

#[test]
fn a_new_outline_needs_a_new_map_and_the_same_data_is_stored_once() {
    let s = setup();
    let nord = member_of(&s, "nord");
    s.w.source.borrow_mut().answers.push((200, overpass()));
    let first = build(&s, &nord, "n1");
    let hash = first.json["ready"][0]["hash"].clone();
    assert_eq!(s.w.command(&s.owner, &s.aktion, gebiet_rev("n1", "nord", 0.0001, 1))["t"], "accepted");
    let moved = s.w.get(&map_path(&s, "n1"), &nord);
    assert_eq!(moved.json["complete"], false, "the outline changed: the old map does not fit");
    assert_ne!(moved.json["outline"], first.json["outline"]);
    assert_eq!(build(&s, &nord, "n1").code(), "rate_limited", "a redraw does not buy another request within the minute");
    s.w.advance(60_000);
    s.w.source.borrow_mut().answers.push((200, overpass()));
    let rebuilt = build(&s, &nord, "n1");
    assert_eq!(rebuilt.json["ready"][0]["hash"], hash, "the same data has the same name");
    let stored: Value = json!(futures::executor::block_on(flyermap_host::db::Db::all(
        &s.w.app.db,
        &flyermap_host::db::stmt("SELECT COUNT(*) AS n FROM map_parts", Vec::new())
    ))
    .unwrap()[0]["n"]
        .clone());
    assert_eq!(stored, 1, "and is stored once");
}
