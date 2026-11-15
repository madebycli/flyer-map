//! What an event means for the state: the world, or the sheet of the Gebiet it is about. This is the function both sides share.
use crate::{
    event::{Entry, Event},
    sheet::Sheet,
    world::World,
};
use fm_rights::GebietId;
use std::collections::BTreeMap;

/// The sheets someone holds. The server holds those in use and loads the one a command is about before it judges it; a device holds those of the
/// Gebiete it has opened. An event about a sheet that is not held is skipped: whoever opens the Gebiet later gets the sheet as it then is.
pub trait Sheets {
    fn get(&self, gebiet: &GebietId) -> Option<&Sheet>;
    fn get_mut(&mut self, gebiet: &GebietId) -> Option<&mut Sheet>;
}

impl Sheets for BTreeMap<GebietId, Sheet> {
    fn get(&self, gebiet: &GebietId) -> Option<&Sheet> {
        BTreeMap::get(self, gebiet)
    }
    fn get_mut(&mut self, gebiet: &GebietId) -> Option<&mut Sheet> {
        BTreeMap::get_mut(self, gebiet)
    }
}

/// Apply one event that `by` caused. Applying the same event again changes nothing.
pub fn apply_event(world: &mut World, sheets: &mut impl Sheets, by: &str, event: &Event) {
    if world.apply(event) {
        return;
    }
    if let Some(sheet) = event.gebiet().and_then(|gebiet| sheets.get_mut(gebiet)) {
        sheet.apply(by, event);
    }
}

/// Apply one entry of the log.
pub fn apply(world: &mut World, sheets: &mut impl Sheets, entry: &Entry) {
    apply_event(world, sheets, &entry.by, &entry.event);
}
