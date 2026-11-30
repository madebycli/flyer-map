//! The directory in front of the Aktionen: who gets through to an Aktion, as whom, and whose connections end when rights end. The Aktionen
//! are a fake that says who the link names; what an Aktion decides is tested where it lives (`fm-aktion`, `fm-edge`).
mod support;

use fm_directory::akteur::Link;
use serde_json::json;
use support::{World, ORIGIN};

struct Setup {
    w: World,
    owner: String,
    org: String,
    aktion: String,
}

fn setup() -> Setup {
    let w = World::new();
    let (owner, org) = w.organisation("anna");
    let aktion = w.aktion(&owner, &org);
    Setup { w, owner, org, aktion }
}

fn guest(s: &Setup) -> String {
    s.w.guest(&s.owner, "viewer", json!({ "kind": "aktion", "org": s.org, "aktion": s.aktion }))
}

fn grant_of_guest(s: &Setup) -> String {
    let people = s.w.get(&format!("/v6/aktionen/{}/people", s.aktion), &s.owner).json;
    people["people"].as_array().unwrap().iter().find(|p| p["role"] == "viewer").unwrap()["grant_id"].as_str().unwrap().to_string()
}

#[test]
fn a_stranger_gets_nothing_and_wakes_nothing() {
    let w = World::new();
    let (anna, org) = w.organisation("anna");
    let aktion = w.aktion(&anna, &org);
    let (emil, _) = w.organisation("emil");
    for part in ["snapshot", "marks?gebiet=n1", "catchup?since=0"] {
        let r = w.get(&format!("/v6/aktionen/{aktion}/{part}"), &emil);
        assert_eq!((r.status, r.code()), (404, "not_found"), "{part}");
    }
    assert_eq!(w.post(&format!("/v6/aktionen/{aktion}/push"), json!({ "commands": [] }), Some(&emil)).code(), "not_found");
    assert_eq!(w.connect(&emil, &aktion).unwrap_err().code(), "not_found");
    assert_eq!(w.get(&format!("/v6/aktionen/{aktion}/snapshot"), "").status, 401, "no session at all");
    assert_eq!(w.get("/v6/aktionen/no-such-aktion/snapshot", &anna).status, 404);
    assert_eq!(w.app.akteure.woken(), 0, "no Aktion was asked anything for any of this");
}

#[test]
fn the_aktion_hears_who_the_session_is_never_what_a_client_claims() {
    let s = setup();
    let (emil, _) = s.w.organisation("emil");
    // a link as the directory would make it, for an owner: a client cannot hand it over
    let forged = Link::new(
        &s.org,
        &s.aktion,
        "per_forged",
        "ses_forged",
        &fm_identity::AccessSet::new(vec![fm_identity::Grant::new(
            fm_identity::Role::Owner,
            fm_identity::Scope::Organisation { org: fm_identity::OrgId::new(&s.org) },
        )]),
    )
    .encode();
    let path = format!("/v6/aktionen/{}/snapshot", s.aktion);
    assert_eq!(s.w.call_with("GET", &path, None, Some(&emil), &[("x-fm-link", &forged)]).code(), "not_found");
    let r = s.w.call_with("GET", &path, None, Some(&s.owner), &[("x-fm-link", &forged)]);
    assert_eq!(r.status, 200);
    assert_eq!(r.json["principal"], s.w.who(&s.owner), "served as what the session is, not as what the header says");
    assert_eq!(r.json["path"], "https://akteur.internal/snapshot");
}

#[test]
fn a_grant_that_ends_ends_the_access_at_once() {
    let s = setup();
    let nord = guest(&s);
    let path = format!("/v6/aktionen/{}/snapshot", s.aktion);
    assert_eq!(s.w.get(&path, &nord).status, 200);
    let grant = grant_of_guest(&s);
    assert_eq!(s.w.call("DELETE", &format!("/v6/grants/{grant}"), None, Some(&s.owner)).status, 200);
    assert_eq!(s.w.get(&path, &nord).code(), "not_found", "the directory is the truth, the next request already knows");
}

#[test]
fn the_directory_guards_what_it_forwards() {
    let s = setup();
    let path = format!("/v6/aktionen/{}/push", s.aktion);
    assert_eq!(s.w.call_with("POST", &path, None, Some(&s.owner), &[("content-type", "text/plain")]).code(), "unsupported_media_type");
    assert_eq!(s.w.call("GET", &path, None, Some(&s.owner)).code(), "method_not_allowed");
    assert_eq!(s.w.call("POST", &format!("/v6/aktionen/{}/snapshot", s.aktion), Some(json!({})), Some(&s.owner)).code(), "method_not_allowed");
    let huge = s.w.post(&path, json!({ "commands": [], "pad": "x".repeat(2 * 1024 * 1024) }), Some(&s.owner));
    assert_eq!(huge.code(), "too_large");
}

#[test]
fn an_archived_aktion_can_be_read_but_not_changed() {
    let s = setup();
    futures::executor::block_on(fm_directory::directory::aktionen::archive(&s.w.app.db, &s.aktion, s.w.clock.get())).unwrap();
    assert_eq!(s.w.get(&format!("/v6/aktionen/{}/snapshot", s.aktion), &s.owner).status, 200);
    let r = s.w.post(&format!("/v6/aktionen/{}/push", s.aktion), json!({ "commands": [] }), Some(&s.owner));
    assert_eq!((r.status, r.code()), (403, "forbidden"));
}

#[test]
fn an_aktion_that_does_not_answer_is_unavailable_and_the_cause_stays_in_the_log() {
    let s = setup();
    s.w.app.akteure.set_down(true);
    let r = s.w.get(&format!("/v6/aktionen/{}/snapshot", s.aktion), &s.owner);
    assert_eq!((r.status, r.code()), (503, "unavailable"));
    assert!(!r.json.to_string().contains("down for the test"), "what went wrong is for the log, not for the client");
    assert!(s.w.logs.borrow().iter().any(|l| l.contains("down for the test")));
}

#[test]
fn ending_rights_closes_exactly_the_connections_they_let_in() {
    let s = setup();
    let a = &s.w.app.akteure;
    let second = s.w.post("/v6/session/password", json!({ "handle": "anna", "password": "correct horse battery", "label": "Tablet" }), None).cookie.unwrap();
    let (phone, tablet) = (s.w.connect(&s.owner, &s.aktion).unwrap(), s.w.connect(&second, &s.aktion).unwrap());
    // 1. signing one device out closes that device's connection and no other
    let devices = s.w.get("/v6/devices", &s.owner).json;
    let device = devices["devices"].as_array().unwrap().iter().find(|d| d["label"] == "Tablet").unwrap()["id"].as_str().unwrap().to_string();
    assert_eq!(s.w.call("DELETE", &format!("/v6/devices/{device}"), None, Some(&s.owner)).status, 200);
    assert!(!a.is_open(&tablet) && a.is_open(&phone));
    // 2. a grant that ends closes every device of that person in the Aktion, and no one else's
    let nord = guest(&s);
    let guest_phone = s.w.connect(&nord, &s.aktion).unwrap();
    assert_eq!(s.w.call("DELETE", &format!("/v6/grants/{}", grant_of_guest(&s)), None, Some(&s.owner)).status, 200);
    assert!(!a.is_open(&guest_phone) && a.is_open(&phone));
    // 3. a new password signs the other devices out, the one that asked stays
    let third = s.w.post("/v6/session/password", json!({ "handle": "anna", "password": "correct horse battery", "label": "Laptop" }), None).cookie.unwrap();
    let laptop = s.w.connect(&third, &s.aktion).unwrap();
    let changed = s.w.post("/v6/me/password", json!({ "current": "correct horse battery", "new": "another long passphrase" }), Some(&s.owner));
    assert_eq!(changed.status, 200, "{:?}", changed.json);
    assert!(!a.is_open(&laptop) && a.is_open(&phone));
    // 4. signing out closes the connection of that session
    assert_eq!(s.w.post("/v6/session/logout", json!({}), Some(&s.owner)).status, 200);
    assert!(!a.is_open(&phone));
}

#[test]
fn a_failed_kick_does_not_undo_the_change() {
    let s = setup();
    let a = &s.w.app.akteure;
    let conn = s.w.connect(&s.owner, &s.aktion).unwrap();
    a.set_down(true);
    assert_eq!(s.w.post("/v6/session/logout", json!({}), Some(&s.owner)).status, 200);
    assert!(s.w.logs.borrow().iter().any(|l| l.contains("kick failed")));
    a.set_down(false);
    assert_eq!(s.w.get("/v6/me", &s.owner).status, 401, "the session is over whatever happened to the connection");
    assert!(a.is_open(&conn), "the connection is still there: only the kick failed");
}

#[test]
fn a_socket_from_another_site_is_refused() {
    let s = setup();
    let r = s.w.connect_from(&s.owner, &s.aktion, "https://evil.test").unwrap_err();
    assert_eq!((r.status, r.code()), (403, "cross_origin"));
    assert!(s.w.connect_from(&s.owner, &s.aktion, ORIGIN).is_ok());
}

#[test]
fn the_maps_of_6_are_gone() {
    let s = setup();
    for path in [format!("/v6/aktionen/{}/gebiete/n1/map", s.aktion), format!("/v6/maps/{}", "a".repeat(32))] {
        assert_eq!(s.w.get(&path, &s.owner).status, 404, "{path}");
        assert_eq!(s.w.post(&path, json!({}), Some(&s.owner)).status, 404, "{path}");
    }
}

/// Renaming an Aktion (Plan 064 P3): whoever manages it may; a viewer of it may not; a stranger does not find it; the list shows the new
/// name and the audit says who did it.
#[test]
fn an_aktion_is_renamed_by_who_manages_it() {
    let s = setup();
    let path = format!("/v6/aktionen/{}", s.aktion);
    let r = s.w.call("PATCH", &path, Some(json!({ "name": "Herbst" })), Some(&s.owner));
    assert_eq!(r.status, 200, "{:?}", r.json);
    let list = s.w.get("/v6/aktionen", &s.owner).json;
    assert!(list["aktionen"].as_array().unwrap().iter().any(|a| a["id"] == s.aktion.as_str() && a["name"] == "Herbst"), "{list}");
    let viewer = guest(&s);
    assert_eq!(s.w.call("PATCH", &path, Some(json!({ "name": "Nein" })), Some(&viewer)).status, 403);
    let (emil, _) = s.w.organisation("emil");
    assert_eq!(s.w.call("PATCH", &path, Some(json!({ "name": "Nein" })), Some(&emil)).status, 404);
    assert_eq!(s.w.call("PATCH", &path, Some(json!({ "name": "" })), Some(&s.owner)).status, 400);
    let still = s.w.get("/v6/aktionen", &s.owner).json;
    assert!(still["aktionen"].as_array().unwrap().iter().any(|a| a["name"] == "Herbst"), "nothing else renamed it");
    let audit = s.w.get(&format!("/v6/audit?org={}", s.org), &s.owner).json.to_string();
    assert!(audit.contains("aktion.rename"), "{audit}");
}
