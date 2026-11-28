//! The HTTP surface of the Durable Object, against the real Aktion and live channel in memory.
use fm_aktion::{Aktion, Channel, Config, MemJournal, Out};
use fm_domain::{Frame, Limits};
use fm_edge::serve::{part, serve, Part};
use fm_protocol::{ClientFrame, ClientMsg, ServerMsg};
use fm_testkit::*;
use serde_json::{json, Value};

fn open() -> (Aktion<MemJournal>, Channel) {
    let frame = Frame { org: org(), aktion: aktion(), limits: Limits::default() };
    (Aktion::open(MemJournal::default(), frame, Config::default()).unwrap(), Channel::new(4_000))
}

fn body(commands: Vec<fm_domain::Body>) -> Vec<u8> {
    let commands: Vec<_> = commands.into_iter().enumerate().map(|(i, b)| command(&format!("c{i}"), b)).collect();
    json!({ "commands": commands }).to_string().into_bytes()
}

fn parse(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).unwrap()
}

#[test]
fn the_paths_the_edge_forwards_to() {
    assert_eq!(part("/push"), Some(Part::Push));
    assert_eq!(part("/snapshot"), Some(Part::Snapshot));
    assert_eq!(part("/marks?gebiet=a1"), Some(Part::Sheet(gebiet("a1"))));
    assert_eq!(part("/catchup?x=1&since=17"), Some(Part::Catchup(17)));
    for bad in ["/marks", "/marks?gebiet=", "/catchup?since=x", "/live", "/"] {
        assert_eq!(part(bad), None, "{bad}");
    }
}

#[test]
fn a_push_is_answered_once_stored_and_the_sockets_hear_it() {
    let (mut a, mut ch) = open();
    // a subscribed device of another person
    let _ = ch.connect(&a, 1, lead(), NOW);
    let _ = ch.frame(&mut a, 1, ClientFrame::new(ClientMsg::Subscribe { since: None }), NOW);
    let served = serve(&mut a, &mut ch, &admin(), Part::Push, &body(furniture()), NOW);
    assert_eq!(served.status, 200);
    let answer = parse(&served.body);
    assert_eq!(answer["answers"].as_array().unwrap().len(), furniture().len());
    assert!(answer["answers"].as_array().unwrap().iter().all(|a| a["verdict"]["t"] == "accepted"), "{answer}");
    assert_eq!(answer["head"].as_u64(), Some(a.head()));
    assert!(served.outs.iter().any(|o| matches!(o, Out::Send(1, ServerMsg::Entries { .. }))), "the socket is told");
    // the snapshot and a sheet, cut to who asks
    let snap = parse(&serve(&mut a, &mut ch, &anna(), Part::Snapshot, b"", NOW).body);
    assert!(snap["world"]["gebiete"].get("a2").is_some(), "Anna sees the outline of every Gebiet of her world");
    assert!(snap["world"]["gebiete"].get("h1").is_none(), "but not those of Abholen");
    assert!(snap["tallies"].get("a1").is_some() && snap["tallies"].get("a2").is_none(), "and how far only those she may read");
    assert_eq!(serve(&mut a, &mut ch, &anna(), Part::Sheet(gebiet("a2")), b"", NOW).status, 403, "the marks of another Gruppe are not hers to read");
    assert_eq!(serve(&mut a, &mut ch, &anna(), Part::Sheet(gebiet("h1")), b"", NOW).status, 404, "of Abholen she does not even learn");
    assert_eq!(serve(&mut a, &mut ch, &anna(), Part::Sheet(gebiet("a1")), b"", NOW).status, 200);
    let since = parse(&serve(&mut a, &mut ch, &anna(), Part::Catchup(0), b"", NOW).body);
    assert_eq!(since["t"], "entries");
}

#[test]
fn what_is_refused_says_why_and_changes_nothing() {
    let (mut a, mut ch) = open();
    assert_eq!(serve(&mut a, &mut ch, &admin(), Part::Push, b"{", NOW).status, 400);
    let many: Vec<_> = (0..101).map(|i| new_gruppe(&format!("g{i}"))).collect();
    assert_eq!(serve(&mut a, &mut ch, &admin(), Part::Push, &body(many), NOW).status, 413);
    assert_eq!(serve(&mut a, &mut ch, &stranger(), Part::Push, &body(furniture()), NOW).status, 403);
    assert_eq!(serve(&mut a, &mut ch, &stranger(), Part::Snapshot, b"", NOW).status, 403);
    assert_eq!(a.head(), 0, "nothing was stored");
    // a refused command inside an accepted push is answered as refused
    let answer = parse(&serve(&mut a, &mut ch, &anna(), Part::Push, &body(vec![new_gruppe("x")]), NOW).body);
    assert_eq!(answer["answers"][0]["verdict"]["t"], "rejected");
}
