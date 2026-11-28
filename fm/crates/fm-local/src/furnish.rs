//! The try-out Aktion as it is when the app opens: two Gruppen, Gebiete in the made-up town, work already done, a Lauf under way. Everything
//! is put in through the server's own front door (`submit`), as the people of the Aktion would have, so the rules have judged all of it.
use crate::{others::Other, people::caller_of, Local};
use fm_domain::{
    clock::{encode_clock, ClockState},
    Art, Body, Command, GebietId, GebietIn, GruppeId, GruppeIn, Join, Key, LaufId, LaufIn, MarkIn, Status,
};
use fm_field::Field;
use fm_maps::made_up;

/// A Gebiet of the try-out Aktion: id, name, Gruppe, and its blocks in the town (column, row, width, height).
pub(crate) struct Plan {
    pub id: &'static str,
    pub name: &'static str,
    pub gruppe: Option<&'static str>,
    pub art: Art,
    pub parent: Option<&'static str>,
    pub blocks: (i64, i64, i64, i64),
    /// How much is done already, in percent of its houses.
    pub done: u64,
}

pub(crate) const PLANS: [Plan; 7] = [
    Plan { id: "nordstadt", name: "Nordstadt", gruppe: Some("nord"), art: Art::Austeilen, parent: None, blocks: (0, 0, 4, 3), done: 45 },
    Plan { id: "am-hang", name: "Am Hang", gruppe: Some("nord"), art: Art::Austeilen, parent: None, blocks: (4, 0, 3, 3), done: 12 },
    Plan { id: "suedviertel", name: "Südviertel", gruppe: Some("sued"), art: Art::Austeilen, parent: None, blocks: (0, -3, 4, 3), done: 70 },
    Plan { id: "altstadt", name: "Altstadt", gruppe: None, art: Art::Austeilen, parent: None, blocks: (-3, 0, 3, 3), done: 0 },
    Plan { id: "abholen", name: "Sammelbezirk Ost", gruppe: None, art: Art::Abholen, parent: None, blocks: (8, 0, 4, 2), done: 0 },
    Plan { id: "ost-1", name: "Ost 1", gruppe: None, art: Art::Abholen, parent: Some("abholen"), blocks: (8, 0, 2, 2), done: 0 },
    Plan { id: "ost-2", name: "Ost 2", gruppe: None, art: Art::Abholen, parent: Some("abholen"), blocks: (10, 0, 2, 2), done: 0 },
];

/// The outline of a planned Gebiet: whole blocks, pulled in a little (a sub-area more, so that it lies inside its main area).
pub(crate) fn ring_of(plan: &Plan) -> Vec<[f64; 2]> {
    let (i, j, w, h) = plan.blocks;
    made_up::blocks(i, j, w, h, if plan.parent.is_none() { 2.0 } else { 6.0 })
}

/// What the device of the Admin did when the Gebiete were drawn: derive the pieces of their cells, upload them, pin them.
fn pin_maps(local: &mut Local, now: u64) {
    let mut named: Vec<(String, fm_maps::Piece)> = Vec::new();
    for plan in &PLANS {
        let ring = ring_of(plan);
        for cell in fm_domain::map::cells_of(&ring).unwrap_or_default() {
            if named.iter().any(|(_, p)| p.cell == cell) {
                continue;
            }
            let Ok(piece) = fm_maps::derive(&local.source(cell), cell) else { continue };
            if let Ok(name) = local.upload(piece.bytes()) {
                named.push((name, piece));
            }
        }
        if let Some(map) = fm_maps::pins(&ring, &named) {
            let base_rev = local.server.world().gebiet(&GebietId::new(plan.id)).map_or(0, |g| g.rev);
            put(local, "p-kim", Body::MapPin { gebiet: GebietId::new(plan.id), base_rev, map }, now);
        }
    }
    let done = local.server.commit();
    debug_assert!(done.answers.iter().all(|(_, a)| a.verdict.is_accepted()), "the maps are pinned by the rules: {:?}", done.answers);
}

/// The houses of a planned Gebiet, as its pinned pieces give them.
fn field_of(local: &Local, plan: &Plan) -> Field {
    local.server.world().gebiet(&GebietId::new(plan.id)).and_then(|g| local.pinned_field(g)).unwrap_or_default()
}

/// A stamp of a person's device at `wall` (ms).
pub(crate) fn stamp(node: &str, wall: u64, counter: u32) -> fm_domain::OpId {
    encode_clock(&ClockState { wall, counter, node: node.to_string() })
}

fn put(local: &mut Local, principal: &str, body: Body, now: u64) {
    let caller = caller_of(&local.people, principal);
    let cid = local.next_cid(principal);
    local.server.submit(0, &caller, Command { cid, body }, now);
}

pub(crate) fn furnish(local: &mut Local, now: u64) {
    for (id, name, color) in [("nord", "Nord", 0u8), ("sued", "Süd", 1u8)] {
        put(local, "p-kim", Body::Gruppe { gruppe: GruppeIn { id: GruppeId::new(id), name: name.into(), color, base_rev: 0 } }, now);
    }
    for plan in &PLANS {
        let gebiet = GebietIn {
            id: GebietId::new(plan.id),
            art: plan.art,
            gruppe: plan.gruppe.map(GruppeId::new),
            parent: plan.parent.map(GebietId::new),
            name: plan.name.into(),
            ring: ring_of(plan),
            base_rev: 0,
        };
        put(local, "p-kim", Body::Gebiet { gebiet }, now);
    }
    let done = local.server.commit();
    debug_assert!(done.answers.iter().all(|(_, a)| a.verdict.is_accepted()), "the Gebiete are drawn by the rules: {:?}", done.answers);
    pin_maps(local, now);
    // the work so far: in the last hours, by the people of the Gruppe
    for plan in PLANS.iter().filter(|p| p.done > 0) {
        let field = field_of(local, plan);
        let workers: &[&str] = if plan.gruppe == Some("nord") { &["p-anna", "p-mio", "p-lea"] } else { &["p-ben", "p-suse"] };
        let mut marks: Vec<(usize, MarkIn)> = Vec::new();
        for (n, house) in field.houses.iter().enumerate() {
            let roll = local.roll(100);
            if roll >= plan.done {
                continue;
            }
            let status = match local.roll(20) {
                0 => Status::Later,
                1 => Status::NotDeliverable,
                _ => Status::Completed,
            };
            let who = n % workers.len();
            let wall = now - 3 * 60 * 60 * 1000 + n as u64 * 9_000;
            marks.push((who, MarkIn { key: house.key.clone(), status, op: stamp(workers[who], wall, 0) }));
        }
        for (w, worker) in workers.iter().enumerate() {
            let mine: Vec<MarkIn> = marks.iter().filter(|(who, _)| *who == w).map(|(_, m)| m.clone()).collect();
            for chunk in mine.chunks(fm_domain::limits::MAX_MARKS) {
                put(local, worker, Body::Marks { gebiet: GebietId::new(plan.id), marks: chunk.to_vec() }, now);
            }
        }
    }
    // a Lauf under way in the Nordstadt, opened by its Lead
    let run = LaufIn { id: LaufId::new("lauf-nordstadt"), gebiet: GebietId::new("nordstadt"), persons: 3, join: Join::Team };
    put(local, "p-lea", Body::RunStart { run }, now - 50 * 60 * 1000);
    let done = local.server.commit();
    debug_assert!(done.answers.iter().all(|(_, a)| a.verdict.is_accepted()), "the try-out Aktion is furnished by the rules: {:?}", done.answers);
    // the others: they connect, say where they are, and work on through the open houses
    for (principal, gebiet, lauf) in [("p-anna", "nordstadt", true), ("p-lea", "nordstadt", true), ("p-ben", "suedviertel", false)] {
        let open: Vec<Key> = field_of(local, PLANS.iter().find(|p| p.id == gebiet).expect("a planned Gebiet")).houses.into_iter().map(|h| h.key).collect();
        let other = Other::new(local, principal, GebietId::new(gebiet), open, lauf.then(|| LaufId::new("lauf-nordstadt")), now);
        local.others.push(other);
    }
}
