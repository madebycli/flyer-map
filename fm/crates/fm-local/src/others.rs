//! The other people of the try-out Aktion: each one has a connection of their own to the server and marks a house now and then, as people
//! out on the street do. They go through the same front door as the person trying the app.
use crate::{furnish::stamp, people::caller_of, Local};
use fm_domain::{Body, Caller, Command, GebietId, Key, LaufId, MarkIn, Status};
use fm_protocol::{ClientFrame, ClientMsg};

pub(crate) struct Other {
    pub who: Caller,
    conn: u64,
    gebiet: GebietId,
    /// The houses still to go to, in the order of the walk.
    todo: Vec<Key>,
    counter: u32,
}

impl Other {
    pub(crate) fn new(local: &mut Local, principal: &str, gebiet: GebietId, todo: Vec<Key>, lauf: Option<LaufId>, now: u64) -> Other {
        let who = caller_of(&local.people, principal);
        let conn = 2 + local.others.len() as u64;
        let _ = local.channel.connect(&local.server, conn, who.clone(), now);
        let _ = local.channel.frame(&mut local.server, conn, ClientFrame::new(ClientMsg::Subscribe { since: None }), now);
        let _ = local.channel.frame(&mut local.server, conn, ClientFrame::new(ClientMsg::Presence { lauf }), now);
        Other { who, conn, gebiet, todo, counter: 0 }
    }
}

/// One beat of the others: each marks the next house of their walk with a chance of one in three; already marked houses are skipped
/// (somebody else was there).
pub(crate) fn work(local: &mut Local, now: u64) {
    for i in 0..local.others.len() {
        if local.roll(3) != 0 {
            continue;
        }
        let gebiet = local.others[i].gebiet.clone();
        let sheet = local.server.sheet(&local.others[i].who, &gebiet, now).ok().and_then(|bytes| bytes.page());
        let mut held = fm_domain::Sheet::default();
        if let Some(page) = sheet {
            page.lay_over(&mut held);
        }
        let other = &mut local.others[i];
        let next = loop {
            match other.todo.first().cloned() {
                None => break None,
                Some(key) if held.marks.get(&key).is_some_and(|m| !m.removed && m.status != Status::Open) => {
                    other.todo.remove(0);
                }
                Some(key) => {
                    other.todo.remove(0);
                    break Some(key);
                }
            }
        };
        let Some(key) = next else { continue };
        other.counter += 1;
        let status = if other.counter.is_multiple_of(9) { Status::Later } else { Status::Completed };
        let mark = MarkIn { key, status, op: stamp(&other.who.principal, now, other.counter) };
        let (conn, principal) = (other.conn, other.who.principal.clone());
        let cid = local.next_cid(&principal);
        let frame = ClientFrame::new(ClientMsg::Commands { commands: vec![Command { cid, body: Body::Marks { gebiet, marks: vec![mark] } }] });
        let _ = local.channel.frame(&mut local.server, conn, frame, now);
    }
}
