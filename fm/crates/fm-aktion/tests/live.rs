//! The live channel: each device is told what it may know and nothing else, a sender gets its answers once they are stored, and a device that
//! lost sight of something starts over.
use fm_aktion::{Aktion, Channel, Config, ConnState, MemJournal, Out};
use fm_domain::{Art, Body, Caller, Frame, Limits, Status};
use fm_protocol::{ClientFrame, ClientMsg, ProtocolError, ServerMsg};
use fm_rights::{AccessSet, Grant, Role, Scope};
use fm_testkit::*;

fn frame() -> Frame {
    Frame { org: org(), aktion: aktion(), limits: Limits::default() }
}

struct Live {
    aktion: Aktion<MemJournal>,
    channel: Channel,
    cid: u64,
}

const ADMIN: u64 = 1;
const ANNA: u64 = 2;
const BEN: u64 = 3;
const HUGO: u64 = 4;

/// Who is told to be in which Lauf, in short: `anna@l1`.
fn in_lauf(out: &[Out], id: u64) -> String {
    out.iter()
        .filter_map(|o| match o {
            Out::Send(to, ServerMsg::Presence { online }) if *to == id => {
                Some(online.iter().filter_map(|o| o.lauf.as_ref().map(|l| format!("{}@{}", o.principal, l.as_str()))).collect::<Vec<_>>().join(" "))
            }
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// What a device was told, in short.
fn told(out: &[Out], id: u64) -> String {
    let short = |msg: &ServerMsg| match msg {
        ServerMsg::Hello { .. } => "hello".into(),
        ServerMsg::Entries { entries, .. } => format!("entries[{}]", entries.iter().map(|e| e.event.kind()).collect::<Vec<_>>().join(" ")),
        ServerMsg::Answers { answers, .. } => {
            format!("answers[{}]", answers.iter().map(|a| if a.verdict.is_accepted() { "ok" } else { "no" }).collect::<Vec<_>>().join(" "))
        }
        ServerMsg::Resync { .. } => "resync".into(),
        ServerMsg::Presence { online } => format!("presence[{}]", online.iter().map(|o| o.principal.as_str()).collect::<Vec<_>>().join(" ")),
        ServerMsg::Progress { tallies } => format!("progress[{}]", tallies.keys().map(|g| g.as_str()).collect::<Vec<_>>().join(" ")),
        ServerMsg::Pace { .. } => "pace".into(),
        ServerMsg::Error { code } => format!("error[{code:?}]"),
    };
    out.iter()
        .filter_map(|o| match o {
            Out::Send(to, msg) if *to == id => Some(short(msg)),
            Out::Close(to) if *to == id => Some("closed".into()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(", ")
}

impl Live {
    /// The furnished Aktion with the admin, anna, ben and hugo connected and subscribed.
    fn new() -> Live {
        let mut aktion = Aktion::open(MemJournal::default(), frame(), Config::default()).expect("open");
        for (i, body) in furniture().into_iter().enumerate() {
            aktion.submit(0, &admin(), command(&format!("f{i}"), body), NOW);
        }
        aktion.commit();
        let mut live = Live { aktion, channel: Channel::new(4_000), cid: 0 };
        for (id, who) in [(ADMIN, admin()), (ANNA, anna()), (BEN, ben()), (HUGO, helper("hugo"))] {
            assert_eq!(told(&live.channel.connect(&live.aktion, id, who, NOW), id), "hello");
            live.say(id, ClientMsg::Subscribe { since: None });
        }
        live.commit();
        live
    }
    fn say(&mut self, id: u64, msg: ClientMsg) -> Vec<Out> {
        self.channel.frame(&mut self.aktion, id, ClientFrame::new(msg), NOW)
    }
    fn send(&mut self, id: u64, body: Body) {
        self.cid += 1;
        let out = self.say(id, ClientMsg::Commands { commands: vec![command(&format!("c{}", self.cid), body)] });
        assert!(out.is_empty(), "nothing is said before the beat is stored");
    }
    fn commit(&mut self) -> Vec<Out> {
        self.channel.commit(&mut self.aktion, NOW)
    }
}

fn one(g: &str, n: usize) -> Body {
    marks(g, vec![mark(house(n), Status::Completed, stamp(NOW, "x"))])
}

#[test]
fn each_device_is_told_what_it_may_know() {
    let mut live = Live::new();
    live.send(ANNA, one("a1", 1));
    live.send(BEN, one("a2", 1));
    live.send(BEN, one("a1", 2));
    live.send(ADMIN, area("a3", Art::Austeilen, None, None, square(2, 0), 0));
    live.send(ADMIN, one("h1", 1));
    let out = live.commit();
    assert_eq!(told(&out, ADMIN), "answers[ok ok], entries[mark-set mark-set gebiet-set mark-set], progress[a1 a2 h1]");
    assert_eq!(
        told(&out, ANNA),
        "answers[ok], entries[mark-set gebiet-set], progress[a1]",
        "her mark and the new outline; not ben's marks, nothing of Abholen"
    );
    assert_eq!(told(&out, BEN), "answers[ok no], entries[mark-set gebiet-set], progress[a2]");
    assert_eq!(told(&out, HUGO), "entries[mark-set], progress[h1]", "a Helper reads the world of Abholen");
    let quiet = live.commit();
    assert!(quiet.is_empty(), "nothing happened, nothing is said");
}

#[test]
fn whoever_sees_more_or_less_than_before_starts_over_and_nobody_else_does() {
    let mut live = Live::new();
    live.send(ADMIN, area("a1", Art::Austeilen, Some("sued"), None, square(0, 0), 1));
    let out = live.commit();
    assert_eq!(told(&out, ANNA), "resync", "a1 was her Gruppe's: she may no longer read it");
    assert_eq!(told(&out, BEN), "resync", "ben gains it, and with it things he was never told (a Lauf in it, how far it is)");
    assert_eq!(told(&out, ADMIN), "answers[ok], entries[gebiet-set]");
    assert_eq!(told(&out, HUGO), "entries[]", "nothing for him to see, but he learns where the log stands");
    live.send(ADMIN, one("a1", 1));
    let out = live.commit();
    assert_eq!((told(&out, ANNA), told(&out, BEN)), ("entries[]".into(), "entries[mark-set], progress[a1]".into()));
}

#[test]
fn a_device_that_comes_back_gets_what_it_missed_or_is_told_to_start_over() {
    let mut live = Live::new();
    let head = live.aktion.head();
    live.channel.disconnect(ANNA);
    live.send(BEN, one("a2", 1));
    live.send(ADMIN, one("a1", 1));
    live.commit();
    live.send(ADMIN, one("a1", 2));
    assert_eq!(told(&live.channel.connect(&live.aktion, ANNA, anna(), NOW), ANNA), "hello");
    let back = live.say(ANNA, ClientMsg::Subscribe { since: Some(head) });
    assert_eq!(told(&back, ANNA), "entries[mark-set mark-set], progress[a1]", "the open beat was stored first; ben's mark is not hers to see");
    assert_eq!(told(&back, ADMIN), "answers[ok], entries[mark-set], progress[a1], presence[admin ben hugo]", "anna had gone; she is back with the next beat");
    assert_eq!(told(&live.commit(), ADMIN), "presence[admin anna ben hugo]");
    assert_eq!(told(&live.say(ANNA, ClientMsg::Subscribe { since: Some(head + 99) }), ANNA), "resync", "a position that never was");
}

#[test]
fn who_may_not_enter_is_turned_away_and_who_loses_access_is_closed() {
    let mut live = Live::new();
    assert_eq!(told(&live.channel.connect(&live.aktion, 9, stranger(), NOW), 9), "error[Forbidden], closed");
    assert_eq!(
        told(&live.channel.frame(&mut live.aktion, ANNA, ClientFrame { v: 6, msg: ClientMsg::Subscribe { since: None } }, NOW), ANNA),
        "error[Version], closed"
    );
    assert_eq!(live.channel.len(), 3);
    // ben is removed from the Aktion: every connection of his is closed
    live.channel.connect(&live.aktion, 7, ben(), NOW);
    assert_eq!(told(&live.channel.kick("ben", None), BEN), "error[Forbidden], closed");
    assert_eq!(live.channel.len(), 2);
    // a guest whose access runs out is closed by the next sweep
    let scope = Scope::Gruppe { org: org(), aktion: aktion(), gruppe: gruppe("nord") };
    let guest = Caller::new("gast", AccessSet::new(vec![Grant::new(Role::Member, scope).until(NOW + 1_000)]));
    live.channel.connect(&live.aktion, 8, guest, NOW);
    assert!(live.channel.sweep(&live.aktion, NOW + 999).is_empty());
    assert_eq!(told(&live.channel.sweep(&live.aktion, NOW + 1_000), 8), "error[Forbidden], closed");
    let _ = ProtocolError::Slow;
}

#[test]
fn presence_is_told_when_it_changes_and_the_channel_survives_a_sleep_of_the_server() {
    let mut live = Live::new();
    // (a Lauf in the Gebiet of the Gruppe sued, so that the marks below in a1 do not count for it)
    live.send(ADMIN, run_start("l1", "a2"));
    live.commit();
    live.say(BEN, ClientMsg::Presence { lauf: Some(fm_domain::LaufId::new("l1")) });
    assert_eq!(told(&live.commit(), HUGO), "presence[admin anna ben hugo]");
    assert!(live.commit().is_empty());
    // the host kept one state per socket; after a sleep the channel is the same
    let kept: Vec<(u64, ConnState)> = [(ADMIN, admin()), (ANNA, anna())]
        .into_iter()
        .map(|(id, who)| (id, ConnState { principal: who.principal, access: who.access, subscribed: true, lauf: None }))
        .collect();
    let stored = serde_json::to_string(&kept[1].1).expect("a state is small JSON");
    assert!(stored.len() < 400, "it fits with a socket: {} bytes", stored.len());
    live.channel = Channel::restore(&live.aktion, 4_000, kept, NOW);
    live.send(ADMIN, one("a1", 5));
    let out = live.commit();
    assert_eq!(told(&out, ANNA), "entries[mark-set], progress[a1]");
    assert_eq!(told(&out, BEN), "", "ben's socket was not among those kept");
}

/// Who is out with a Lauf is what the rules allow (Plan 064 N5): a Lauf that is not there or not the person's is not told, and a Lauf that
/// ends has nobody in it any more.
#[test]
fn only_who_may_be_in_a_lauf_is_told_to_be_in_it() {
    let mut live = Live::new();
    let l1 = || Some(fm_domain::LaufId::new("l1"));
    live.say(ANNA, ClientMsg::Presence { lauf: l1() });
    assert_eq!(told(&live.commit(), ADMIN), "", "no such Lauf: nothing to tell");
    live.send(ADMIN, run_start("l1", "a1"));
    live.commit();
    live.say(ANNA, ClientMsg::Presence { lauf: l1() });
    live.say(BEN, ClientMsg::Presence { lauf: l1() });
    live.say(HUGO, ClientMsg::Presence { lauf: l1() });
    assert_eq!(in_lauf(&live.commit(), ADMIN), "anna@l1", "ben is of another Gruppe, hugo does not see Austeilen");
    live.send(ADMIN, Body::RunEnd { id: fm_domain::LaufId::new("l1") });
    let out = live.commit();
    assert_eq!(told(&out, ADMIN), "answers[ok], entries[lauf-ended], presence[admin anna ben hugo]");
    assert_eq!(in_lauf(&out, ADMIN), "", "an ended Lauf has nobody in it");
    assert!(out.iter().any(|o| matches!(o, Out::Store(id, state) if *id == ANNA && state.lauf.is_none())), "and the socket's state says so");
}
