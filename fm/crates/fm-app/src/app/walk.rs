//! Strecke, as in v5: street pieces are tapped in order and the way runs through them along the streets; houses tapped one by one join
//! (a second tap takes one out). What the way would set is shown on the map before anything is set, with a line over the bench: how many
//! houses and metres, or what is missing ("Endpunkt antippen", "Nicht verbunden"). "Setzen" gives it all the chosen status in one
//! step, taken back as one.
use super::{actions, state::Ui};
use crate::core::Core;
use fm_domain::{EntityKind, Key};
use leptos::prelude::*;

/// Where a Strecke stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stand {
    /// Nothing tapped.
    #[default]
    Empty,
    /// One street piece: the way needs its other end.
    NeedEnd,
    /// Two tapped pieces have no way between them in the Gebiet.
    Apart,
    /// Something to set.
    Ready,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub stand: Stand,
    /// What the map shows: the way (or the tapped pieces while there is none yet) and the houses.
    pub shown: Vec<Key>,
    /// What "Setzen" sets.
    pub set: Vec<Key>,
    pub streets: usize,
    pub houses: usize,
    pub metres: f64,
}

impl Plan {
    /// The line over the bench.
    pub fn line(&self) -> String {
        let houses = crate::model::words::houses(self.houses as u32);
        match self.stand {
            Stand::Empty => "Straße oder Häuser antippen".into(),
            Stand::NeedEnd if self.houses > 0 => format!("{houses} · Endpunkt antippen"),
            Stand::NeedEnd => "Endpunkt antippen".into(),
            Stand::Apart => "Nicht verbunden: anderen Punkt wählen".into(),
            Stand::Ready if self.streets == 0 => houses,
            // the pieces are ten metres each: how long the way is says more than how many pieces it has
            Stand::Ready => format!("{houses} · {}", metres(self.metres)),
        }
    }
}

fn metres(m: f64) -> String {
    if m >= 1000.0 {
        format!("{:.1} km", m / 1000.0).replace('.', ",")
    } else {
        format!("{} m", (m / 10.0).round() as u32 * 10)
    }
}

/// The Strecke as it stands (tracks the taps and the Gebiet).
pub fn plan(core: Core, ui: Ui) -> Plan {
    let Some(gebiet) = ui.working.get() else { return Plan::default() };
    let taps = ui.walk.get();
    if taps.is_empty() {
        return Plan::default();
    }
    let Some(ground) = core.ground(&gebiet) else { return Plan::default() };
    let (field, index) = (&ground.field, &ground.index);
    let pieces: Vec<u32> = taps.iter().filter_map(|k| field.streets.iter().position(|s| &s.key == k).map(|i| i as u32)).collect();
    let picked: Vec<Key> = taps.iter().filter(|k| k.kind() == Some(EntityKind::House)).cloned().collect();
    let way = match pieces.len() {
        0 => Some(Vec::new()),
        1 => None,
        _ => index.route(&pieces),
    };
    let stand = match (&way, pieces.len()) {
        (Some(_), _) => Stand::Ready,
        (None, 1) => Stand::NeedEnd,
        (None, _) => Stand::Apart,
    };
    let m = ui.marking.get();
    let along = |list: &[u32]| {
        let mut out = super::tools::street_keys(index, field, list.iter().copied(), m);
        for k in &picked {
            if !out.contains(k) {
                out.push(k.clone());
            }
        }
        out
    };
    let (shown, set) = match &way {
        Some(w) => (along(w), along(w)),
        // no way yet: the tapped pieces are shown (where one tapped), only the houses picked one by one could be set
        None => (along(&pieces), picked.clone()),
    };
    let counted = way.as_deref().unwrap_or(&[]);
    let houses = set.iter().filter(|k| k.kind() == Some(EntityKind::House)).count();
    Plan {
        stand: if set.is_empty() && stand == Stand::Ready { Stand::Empty } else { stand },
        shown,
        set,
        streets: counted.len(),
        houses,
        metres: index.length_m(counted),
    }
}

/// "Setzen": what the Strecke holds gets the chosen status, in one step that can be taken back. The taps stay when nothing could be set,
/// so the Strecke can be corrected instead of redone (as in v5).
pub fn apply(core: Core, ui: Ui) {
    let Some(gebiet) = ui.working.get_untracked() else { return };
    let p = untrack(|| plan(core, ui));
    if p.set.is_empty() {
        return;
    }
    ui.walk.set(Vec::new());
    actions::apply(core, ui, &gebiet, &p.set, false);
}
