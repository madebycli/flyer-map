//! The small part of an Aktion: Gruppen, Gebiete, Läufe. A few hundred things, held whole on the server and on every device that may see them.
use crate::{
    event::Event,
    ids::LaufId,
    model::{Collected, Gebiet, Gruppe, Lauf},
};
use fm_rights::{GebietId, GruppeId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

fn is_false(flag: &bool) -> bool {
    !*flag
}

/// A thing and whether it is deleted. A deleted thing stays (its id is never used again, and its revision still counts) and stays deleted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Held<T> {
    pub value: T,
    #[serde(default, skip_serializing_if = "is_false")]
    pub deleted: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct World {
    pub gruppen: BTreeMap<GruppeId, Held<Gruppe>>,
    pub gebiete: BTreeMap<GebietId, Held<Gebiet>>,
    pub laeufe: BTreeMap<LaufId, Lauf>,
}

/// Take `new` unless what is held is of a later revision. Deleted stays deleted.
fn put<K: Ord, T>(map: &mut BTreeMap<K, Held<T>>, id: K, new: T, rev: impl Fn(&T) -> u64) {
    match map.get_mut(&id) {
        Some(held) if rev(&held.value) <= rev(&new) => held.value = new,
        Some(_) => {}
        None => {
            map.insert(id, Held { value: new, deleted: false });
        }
    }
}

impl World {
    /// What a world event means. `false`: the event is not about the world (it is about marks or notes).
    pub fn apply(&mut self, event: &Event) -> bool {
        match event {
            Event::GruppeSet { gruppe } => put(&mut self.gruppen, gruppe.id.clone(), gruppe.clone(), |g| g.rev),
            Event::GruppeRemoved { id, rev } => {
                if let Some(held) = self.gruppen.get_mut(id).filter(|h| h.value.rev <= *rev) {
                    held.value.rev = *rev;
                    held.deleted = true;
                }
            }
            Event::GebietSet { gebiet } => put(&mut self.gebiete, gebiet.id.clone(), gebiet.clone(), |g| g.rev),
            Event::GebietRemoved { id, rev } => {
                if let Some(held) = self.gebiete.get_mut(id).filter(|h| h.value.rev <= *rev) {
                    held.value.rev = *rev;
                    held.deleted = true;
                }
            }
            // these two carry no revision: they mean what they say in the order of the log
            Event::Collected { gebiet, by, at } => {
                if let Some(held) = self.gebiete.get_mut(gebiet) {
                    held.value.collected = Some(Collected { by: by.clone(), at: *at });
                }
            }
            Event::Released { gebiet } => {
                if let Some(held) = self.gebiete.get_mut(gebiet) {
                    held.value.collected = None;
                }
            }
            Event::LaufSet { lauf } | Event::LaufEnded { lauf } => {
                if self.laeufe.get(&lauf.id).is_none_or(|old| old.rev <= lauf.rev) {
                    self.laeufe.insert(lauf.id.clone(), lauf.clone());
                }
            }
            Event::MarkSet { .. } | Event::MarksRemoved { .. } | Event::NoteSet { .. } | Event::NotesRemoved { .. } | Event::HandedOver { .. } => return false,
        }
        true
    }

    /// The Gebiet, if it is there and not deleted.
    pub fn gebiet(&self, id: &GebietId) -> Option<&Gebiet> {
        self.gebiete.get(id).filter(|h| !h.deleted).map(|h| &h.value)
    }

    /// The Gruppe, if it is there and not deleted.
    pub fn gruppe(&self, id: &GruppeId) -> Option<&Gruppe> {
        self.gruppen.get(id).filter(|h| !h.deleted).map(|h| &h.value)
    }
}
