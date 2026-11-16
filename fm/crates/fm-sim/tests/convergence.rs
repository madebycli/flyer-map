//! The proof the architecture rests on: after any weather, every device shows exactly what the server would show its person, and no edit a
//! person saw take effect is lost.
use fm_domain::{GebietId, Sheet, World};
use fm_sim::Sim;
use fm_testkit::*;

fn people() -> Vec<fm_domain::Caller> {
    // anna has two phones
    vec![admin(), lead(), anna(), anna(), ben(), helper("hugo"), helper("heidi"), viewer()]
}

/// What is there: a device keeps what was deleted as a tombstone, the server does not show it.
fn live(world: &World) -> World {
    let mut world = world.clone();
    world.gruppen.retain(|_, h| !h.deleted);
    world.gebiete.retain(|_, h| !h.deleted);
    world
}

fn run(seed: u64, steps: usize) -> Sim {
    let mut sim = Sim::new(seed, people());
    for _ in 0..steps {
        sim.step();
    }
    sim.settle();
    for p in 0..sim.phones.len() {
        let who = sim.phones[p].who.clone();
        let name = format!("seed {seed}, phone {p} ({})", who.principal);
        let truth = sim.truth(&who);
        assert_eq!(live(sim.phones[p].device.world()), truth, "{name}: the world");
        let opened: Vec<GebietId> = sim.phones[p].device.opened().into_iter().cloned().collect();
        for g in &opened {
            match sim.true_sheet(&who, g) {
                Ok(sheet) => assert_eq!(sim.phones[p].device.sheet(g), Some(sheet), "{name}: the sheet of {g}"),
                Err(_) => assert_eq!(sim.phones[p].device.sheet(g), None, "{name}: holds {g}, which it may not read"),
            }
        }
        let readable: Vec<GebietId> = sim.server.snapshot(&who, sim.now).map(|s| s.tallies.into_keys().collect()).unwrap_or_default();
        for g in &readable {
            assert_eq!(sim.phones[p].device.tally(g), sim.server.tally(g), "{name}: how far {g} is");
        }
    }
    // no edit a person saw take effect is lost: the server holds it, or something newer that came from elsewhere
    for p in 0..sim.phones.len() {
        let made = sim.phones[p].made.clone();
        for ((g, key), (op, status)) in made {
            let sheet: Sheet = sim.true_sheet(&admin(), &g).unwrap_or_default();
            let lost = format!("seed {seed}, phone {p}: the mark on {key} in {g} stamped {op} is lost");
            let Some(held) = sheet.marks.get(&key) else { panic!("{lost} (the server holds nothing)") };
            if held.op == op {
                assert!(held.status == status && !held.removed, "{lost} (the stamp is there, the status is not)");
            } else {
                // (a newer stamp can be the person's own: a mark of theirs handed over from another Gebiet)
                assert!(held.op > op, "{lost} (the server holds {:?}, an older edit)", held.op);
            }
        }
    }
    sim
}

#[test]
fn after_any_weather_every_device_shows_what_the_server_shows_and_nothing_is_lost() {
    let (mut seen, mut made) = (std::collections::BTreeMap::new(), vec![0; 8]);
    for seed in [1, 2, 3, 0xC0FFEE, 0xBAD5EED, 20261115] {
        let sim = run(seed, 9_000);
        for (what, n) in &sim.stats {
            *seen.entry(*what).or_insert(0) += n;
        }
        let stand: Vec<usize> = sim.phones.iter().map(|p| p.made.len()).collect();
        assert!(
            sim.server.head() > 200 && stand.iter().sum::<usize>() > 150,
            "seed {seed}: things happened (head {}, marks that stand {stand:?})",
            sim.server.head()
        );
        made.iter_mut().zip(&stand).for_each(|(sum, n)| *sum += n);
    }
    // the proof is worth what the phones did: everybody who may mark did, on every phone (in one run a Gruppe may lose its Gebiete early)
    assert!(made[..7].iter().all(|n| *n >= 60) && made[7] == 0, "marks that stand, per phone: {made:?} (the last one only looks)");
    for what in ["crashes", "sleeps", "connections lost", "storage faults felt", "fetches lost"] {
        assert!(seen.get(what).copied().unwrap_or(0) >= 20, "{what} happened often enough: {seen:?}");
    }
}

/// Many more seeds, for a run by hand after a change to the sync (`cargo test -p fm-sim -- --ignored`); about half a minute.
#[test]
#[ignore = "long: run by hand after a change to the sync"]
fn the_same_over_many_more_seeds() {
    for seed in 100..250 {
        run(seed, 7_000);
    }
}
