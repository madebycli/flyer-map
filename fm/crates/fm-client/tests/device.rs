//! One device against the real server of an Aktion, step by step: what the person sees and when, what goes out and when, and the corners a
//! random run seldom reaches (a page that arrives late, an app killed at the wrong moment, rights that changed while away).
mod rig;

use fm_aktion::Fault;
use fm_client::Notice;
use fm_domain::{Action, Art, Body, Caller, GruppeIn, Reason, Status};
use fm_protocol::{ClientMsg, ProtocolError, ServerMsg};
use fm_testkit::*;
use rig::{Rig, PACE};

#[test]
fn a_mark_shows_at_once_goes_out_with_the_beat_and_stays_shown_until_it_is_confirmed() {
    let mut rig = Rig::live(anna());
    rig.open("a1");
    rig.mark("a1", 1, Status::Completed);
    assert_eq!(
        (rig.status("a1", 1), rig.device.waiting(), rig.device.tally(&gebiet("a1")).houses),
        (Status::Completed, 1, [0, 1, 0, 0]),
        "seen at once, counted at once"
    );
    assert_eq!(rig.disk.0.marks.len(), 1, "and on the disk before anything else happens");
    rig.mark("a1", 1, Status::Later);
    rig.mark("a1", 2, Status::Completed);
    rig.tick(PACE / 4);
    assert_eq!(rig.commands_sent(), 0, "nothing goes out between two beats");
    rig.tick(PACE);
    assert_eq!(rig.commands_sent(), 1, "the beat: one frame");
    assert!(
        matches!(rig.sent.last(), Some(ClientMsg::Commands { commands }) if matches!(&commands[..], [c] if matches!(&c.body, Body::Marks { marks, .. } if marks.len() == 2))),
        "two keys, the newest edit of each"
    );
    assert_eq!((rig.status("a1", 1), rig.device.waiting()), (Status::Later, 1), "sent, not yet answered: still shown, still waiting");
    rig.beat();
    assert_eq!((rig.status("a1", 1), rig.device.waiting(), rig.stored("a1", 1)), (Status::Later, 0, Some(Status::Later)));
    assert!(rig.device.outbox().settling.is_empty() && rig.device.cursor() == rig.server.head());
    assert!(rig.device.mark(&gebiet("a2"), &house(1), Status::Completed, rig.now).is_err(), "not offered where she may not mark");
    assert!(rig.device.may(Action::Mark, &gebiet("a1"), rig.now) && !rig.device.may(Action::Mark, &gebiet("a2"), rig.now));
}

#[test]
fn offline_edits_survive_the_app_being_killed_and_what_was_sent_goes_out_again_at_once() {
    let mut rig = Rig::live(anna());
    rig.open("a1");
    rig.mark("a1", 1, Status::Completed);
    // the frame leaves the phone and never reaches the server
    rig.hold = true;
    rig.tick(PACE);
    assert_eq!((rig.held.len(), rig.device.outbox().inflight.len()), (1, 1));
    rig.restart();
    assert_eq!(rig.status("a1", 1), Status::Completed, "the copy and the pending edit are back from the disk");
    rig.mark("a1", 2, Status::Completed);
    (rig.hold, rig.held) = (false, vec![]);
    let before = rig.commands_sent();
    rig.tick(0);
    assert_eq!(rig.commands_sent(), before, "connected and greeted, the feed asked for");
    rig.tick(100);
    assert_eq!(rig.commands_sent(), before + 1, "what was sent before goes out again at once, not at the next beat");
    rig.beat();
    rig.tick(PACE);
    rig.beat();
    assert_eq!((rig.stored("a1", 1), rig.stored("a1", 2), rig.device.waiting()), (Some(Status::Completed), Some(Status::Completed), 0));
    // the same without the app being killed: a frame is lost with its connection, and goes out again as soon as the phone is back
    rig.mark("a1", 3, Status::Completed);
    rig.hold = true;
    rig.tick(PACE);
    rig.drop_connection();
    (rig.hold, rig.held) = (false, vec![]);
    let before = rig.commands_sent();
    rig.tick(1_000);
    rig.tick(100);
    assert_eq!(rig.commands_sent(), before + 1, "a second after the connection broke, not twenty");
    rig.beat();
    assert_eq!((rig.stored("a1", 3), rig.device.waiting()), (Some(Status::Completed), 0));
    assert!(rig.told.is_empty());
}

#[test]
fn a_page_that_arrives_late_is_completed_by_what_came_meanwhile() {
    let mut rig = Rig::live(anna());
    let dos = rig.device.open(&gebiet("a1"), rig.now);
    rig.run(dos);
    // the page is read on the server now and travels slowly
    let page = rig.page(&gebiet("a1")).expect("page");
    rig.wants_sheets.clear();
    rig.other(&admin(), marks("a1", vec![mark(house(7), Status::Completed, stamp(rig.now, "adm"))]));
    rig.beat();
    assert_eq!(rig.device.sheet(&gebiet("a1")), None, "the entry came over the channel; the sheet is not here yet");
    let dos = rig.device.got_sheet(page);
    rig.run(dos);
    assert_eq!(rig.status("a1", 7), Status::Completed, "the page did not hold the entry; it was kept and follows the page");
}

#[test]
fn the_same_entries_again_change_nothing() {
    let mut rig = Rig::live(helper("hugo"));
    let head = rig.server.head();
    rig.other(&helper("heidi"), Body::Collect { gebiet: gebiet("h1") });
    rig.beat();
    rig.other(&helper("heidi"), Body::Release { gebiet: gebiet("h1") });
    rig.beat();
    assert_eq!(rig.device.world().gebiet(&gebiet("h1")).and_then(|g| g.collected.clone()), None);
    let Ok(fm_protocol::Catchup::Entries { mut entries, .. }) = rig.server.catchup(&rig.who, head, 10, rig.now) else { panic!("entries") };
    // the frame with the taking arrives a second time
    entries.truncate(1);
    assert_eq!(entries[0].event.kind(), "collected");
    let dos = rig.device.frame(ServerMsg::Entries { entries, head: head + 1 }, rig.now);
    rig.run(dos);
    assert_eq!(rig.device.world().gebiet(&gebiet("h1")).and_then(|g| g.collected.clone()), None, "an entry it has is skipped: the Gebiet is not taken again");
    assert_eq!(rig.device.cursor(), rig.server.head());
}

#[test]
fn when_what_she_may_read_changes_the_device_starts_over_even_if_the_app_is_killed_before() {
    let mut rig = Rig::live(anna());
    rig.open("a1");
    rig.other(&admin(), run_start("l1", "a2"));
    rig.beat();
    assert!(rig.device.world().laeufe.is_empty(), "a Lauf in a Gebiet she may not read");
    // a2 goes to her Gruppe while her phone has no connection: the server's word to start over never reaches it. When it comes back it sees
    // the change in the entries it missed and knows by itself that it was told too little
    rig.drop_connection();
    rig.other(&admin(), area("a2", Art::Austeilen, Some("nord"), None, square(1, 0), 1));
    rig.beat();
    rig.tick(1_000);
    assert!(rig.wants_snapshot && rig.device.base().stale && !rig.device.is_live());
    assert_eq!(rig.device.cursor(), rig.server.head(), "the copy has moved past the change");
    rig.restart();
    rig.tick(0);
    assert!(rig.wants_snapshot, "killed before the snapshot came: it asks again instead of going on with what it holds");
    rig.bring();
    assert_eq!(rig.device.world().laeufe.len(), 1);
    assert!(rig.device.is_live() && !rig.device.base().stale && rig.device.sheet(&gebiet("a1")).is_some(), "and the sheets it held are fetched again");
}

#[test]
fn the_hello_says_what_the_person_may_do_now() {
    let mut rig = Rig::live(anna());
    rig.open("a1");
    rig.drop_connection();
    // while she was away she was made a Viewer
    rig.who = Caller::new("anna", viewer().access);
    rig.tick(60_000);
    assert!(rig.wants_snapshot, "other rights: nothing held is known to be hers to see");
    rig.bring();
    assert!(!rig.device.may(Action::Mark, &gebiet("a1"), rig.now) && rig.device.mark(&gebiet("a1"), &house(1), Status::Completed, rig.now).is_err());
    // and then she was removed altogether
    rig.drop_connection();
    rig.who = stranger();
    rig.tick(60_000);
    assert_eq!(rig.told, [Notice::Shut]);
    rig.tick(600_000);
    assert!(rig.conn.is_none() || !rig.device.is_live(), "it does not try again");
}

#[test]
fn a_command_the_server_refuses_is_told_and_gone_from_the_view() {
    let mut rig = Rig::live(admin());
    let rename = |name: &str| Body::Gruppe { gruppe: GruppeIn { id: gruppe("nord"), name: name.into(), color: 1, base_rev: 1 } };
    let (cid, dos) = rig.device.act(rename("Mitte"), rig.now);
    rig.run(dos);
    assert_eq!(rig.device.world().gruppe(&gruppe("nord")).map(|g| g.name.as_str()), Some("Mitte"), "judged ahead by the same rules, shown at once");
    // somebody else was faster
    rig.other(&lead(), rename("Norden"));
    rig.tick(PACE);
    rig.beat();
    assert_eq!(rig.told, [Notice::Rejected { cid, body: rename("Mitte"), reason: Reason::RevMismatch { current: 2 } }]);
    assert_eq!(rig.device.world().gruppe(&gruppe("nord")).map(|g| g.name.as_str()), Some("Norden"));
    assert_eq!(rig.device.waiting(), 0);
}

#[test]
fn when_the_server_has_used_up_its_day_the_edits_wait_and_nothing_is_lost() {
    let mut rig = Rig::live(anna());
    rig.open("a1");
    rig.mark("a1", 1, Status::Completed);
    rig.tick(PACE);
    rig.server.journal_mut().fail_in = Some((1, Fault::Quota));
    rig.beat();
    assert_eq!((rig.told.clone(), rig.status("a1", 1), rig.stored("a1", 1)), (vec![Notice::Later], Status::Completed, None));
    let sent = rig.commands_sent();
    for _ in 0..10 {
        rig.tick(60_000);
    }
    assert_eq!(rig.commands_sent(), sent, "ten minutes later: the device has not asked again");
    rig.tick(6 * 60_000);
    assert_eq!(rig.commands_sent(), sent + 1);
    rig.beat();
    assert_eq!((rig.stored("a1", 1), rig.device.waiting()), (Some(Status::Completed), 0));
}

#[test]
fn a_server_of_another_version_means_update_and_the_edits_are_kept() {
    let mut rig = Rig::live(anna());
    rig.open("a1");
    rig.mark("a1", 1, Status::Completed);
    let dos = rig.device.frame(ServerMsg::Error { code: ProtocolError::Version }, rig.now);
    rig.run(dos);
    assert_eq!(rig.told, [Notice::Update]);
    rig.tick(10 * PACE);
    assert_eq!(
        (rig.commands_sent(), rig.status("a1", 1), rig.disk.0.marks.len()),
        (0, Status::Completed, 1),
        "nothing is sent into a server it does not understand; the edit waits for the new app"
    );
}

#[test]
fn a_command_is_judged_on_the_device_before_it_is_sent() {
    let rig = Rig::live(anna());
    let taken = Body::Gruppe { gruppe: GruppeIn { id: fm_domain::GruppeId::new("x"), name: "X".into(), color: 1, base_rev: 0 } };
    assert!(matches!(rig.device.check(&taken, rig.now), Err(Reason::Forbidden { .. })), "a Member makes no Gruppe");
    let admin = Rig::live(admin());
    assert_eq!(admin.device.check(&taken, admin.now), Ok(()));
    let over = area("neu", Art::Austeilen, Some("nord"), None, square(0, 0), 0);
    assert!(matches!(admin.device.check(&over, admin.now), Err(Reason::Overlaps { .. })), "lies over a1");
    assert_eq!(admin.device.waiting(), 0, "checking sends nothing");
}

#[test]
fn an_edit_answered_while_the_copy_is_not_yet_written_survives_a_kill_between_the_two_writes() {
    let mut rig = Rig::live(anna());
    rig.open("a1");
    // the browser gathers writes of the large copy; the small outbox is written at once
    rig.base_later = true;
    rig.mark("a1", 1, Status::Completed);
    rig.tick(PACE);
    rig.beat();
    rig.tick(PACE);
    assert!(rig.device.outbox().settling.is_empty(), "in memory the copy holds the edit, so the outbox let it go");
    assert_eq!(rig.disk.0.settling.len(), 1, "on the disk it is held, because the copy there does not hold it yet");
    // killed before the copy is written
    rig.restart();
    assert_eq!(rig.status("a1", 1), Status::Completed, "back from the disk, the edit is shown");
    // the copy catches up: once it is written, the next write of the outbox lets the edit go
    rig.base_later = false;
    rig.tick(0);
    rig.bring();
    rig.tick(PACE);
    rig.beat();
    assert_eq!(rig.status("a1", 1), Status::Completed);
    assert!(rig.disk.1.as_ref().is_some_and(|b| b.cursor >= rig.server.head()), "the copy is written");
    rig.mark("a1", 2, Status::Later);
    assert!(rig.disk.0.settling.is_empty(), "and the outbox no longer holds what the copy has");
}

/// "Mitmachen" (Plan 064 N5): the device says which Lauf the person is out with, and the others see it; after the connection dropped it is
/// said again by itself; once the Lauf has ended nobody is in it.
#[test]
fn the_lauf_one_is_out_with_is_told_and_told_again_after_a_reconnect() {
    let mut rig = Rig::live(anna());
    rig.other(&admin(), run_start("l1", "a1"));
    rig.beat();
    let l1 = fm_domain::LaufId::new("l1");
    let in_it = |rig: &Rig| rig.device.online().iter().any(|o| o.principal == "anna" && o.lauf.as_ref() == Some(&l1));
    let dos = rig.device.join(Some(l1.clone()));
    rig.run(dos);
    rig.beat();
    assert!(in_it(&rig) && rig.device.lauf() == Some(&l1), "the others are told (she hears it too)");
    rig.drop_connection();
    rig.tick(60_000);
    rig.bring();
    rig.beat();
    assert!(rig.device.is_live() && in_it(&rig), "after a reconnect it is said again");
    rig.other(&admin(), Body::RunEnd { id: l1.clone() });
    rig.beat();
    assert!(!in_it(&rig) && rig.device.lauf().is_none(), "an ended Lauf has nobody in it");
}

/// Starting a Lauf and joining it at once: the device says so before the server knows the Lauf (the start is still on its way), and says it
/// again when the Lauf comes back confirmed.
#[test]
fn joining_a_lauf_just_started_on_this_device_counts_once_the_server_has_it() {
    let mut rig = Rig::live(lead());
    let l1 = fm_domain::LaufId::new("l1");
    let (_, dos) = rig.device.act(run_start("l1", "a1"), rig.now);
    rig.run(dos);
    let dos = rig.device.join(Some(l1.clone()));
    rig.run(dos);
    rig.beat();
    rig.tick(PACE);
    rig.beat();
    rig.beat();
    assert!(rig.device.world().laeufe.contains_key(&l1), "the Lauf is stored");
    assert!(rig.device.online().iter().any(|o| o.principal == "lea" && o.lauf.as_ref() == Some(&l1)), "and she is in it: {:?}", rig.device.online());
}

/// A sheet let go while a command that needs it is still on its way (the page of a Lauf closed right after "Lauf beenden"): the device keeps
/// showing what the command does, and lets the sheet go once the server has it (found in the browser: the Lauf showed as running again).
#[test]
fn a_sheet_let_go_while_a_command_needs_it_keeps_the_command_shown() {
    let mut rig = Rig::live(lead());
    let l1 = fm_domain::LaufId::new("l1");
    let a1 = fm_domain::GebietId::new("a1");
    // the page of the Lauf holds the sheet of its Gebiet
    let dos = rig.device.open(&a1, rig.now);
    rig.run(dos);
    rig.bring();
    assert!(rig.device.sheet(&a1).is_some(), "the sheet is brought");
    let (_, dos) = rig.device.act(run_start("l1", "a1"), rig.now);
    rig.run(dos);
    rig.beat();
    rig.tick(PACE);
    rig.beat();
    rig.beat();
    assert!(rig.device.opened().contains(&a1), "the sheet is held");
    let (_, dos) = rig.device.act(Body::RunEnd { id: l1.clone() }, rig.now);
    rig.run(dos);
    let dos = rig.device.close(&a1);
    rig.run(dos);
    // the device judges again before the server answers (here: the person does something else)
    let other = Body::Gruppe { gruppe: GruppeIn { id: fm_domain::GruppeId::new("y"), name: "Y".into(), color: 2, base_rev: 0 } };
    let (_, dos) = rig.device.act(other, rig.now);
    rig.run(dos);
    let ended = |rig: &Rig| rig.device.world().laeufe.get(&l1).map(|l| l.status);
    assert_eq!(ended(&rig), Some(fm_domain::LaufStatus::Ended), "shown ended while it is on its way");
    rig.beat();
    assert_eq!(ended(&rig), Some(fm_domain::LaufStatus::Ended), "and while it settles");
    rig.tick(PACE);
    rig.beat();
    rig.beat();
    assert_eq!(ended(&rig), Some(fm_domain::LaufStatus::Ended), "and once the server has it");
    assert!(!rig.device.opened().contains(&a1), "then the sheet is let go");
}

#[test]
fn a_sonder_marker_shows_at_once_and_is_one_once_the_server_has_it() {
    use fm_domain::note::{Pin, PinStatus};
    let mut rig = Rig::live(anna());
    rig.open("a1");
    let pin = Pin { title: "Altpapier".into(), status: PinStatus::Open };
    let (id, dos) = rig.device.note(None, &gebiet("a1"), &house(1), None, "Hof", Some(&pin), false, rig.now).expect("taken");
    rig.run(dos);
    let shown = |rig: &Rig| rig.device.sheet(&gebiet("a1")).and_then(|s| s.notes.get(&id).and_then(|n| n.pin.clone()));
    assert_eq!(shown(&rig), Some(pin.clone()), "shown at once");
    rig.tick(PACE);
    rig.beat();
    rig.beat();
    assert_eq!((rig.device.waiting(), shown(&rig)), (0, Some(pin.clone())), "and as the server has it");
    let whole = fm_domain::Key::new("a:a1");
    assert_eq!(rig.device.note(None, &gebiet("a1"), &whole, None, "", Some(&pin), false, rig.now).err(), Some(Reason::BadKey), "not on a whole Gebiet");
}
