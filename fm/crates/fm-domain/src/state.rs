//! What an entry of the log means for the state: the world, or the sheet of the Gebiet it is about. This is the function both sides share.
use crate::{event::Entry, sheet::Sheet, world::World};
use fm_rights::GebietId;
use std::collections::BTreeMap;

/// The sheets someone holds. The server holds those in use and loads the one a command is about before it applies anything; a device holds those
/// of the Gebiete it has opened. An entry about a sheet that is not held is skipped: whoever opens the Gebiet later gets the sheet as it then is.
pub trait Sheets {
    fn sheet(&mut self, gebiet: &GebietId) -> Option<&mut Sheet>;
}

impl Sheets for BTreeMap<GebietId, Sheet> {
    fn sheet(&mut self, gebiet: &GebietId) -> Option<&mut Sheet> {
        self.get_mut(gebiet)
    }
}

/// Apply one entry. Applying the same entry again changes nothing.
pub fn apply(world: &mut World, sheets: &mut impl Sheets, entry: &Entry) {
    if world.apply(&entry.event) {
        return;
    }
    if let Some(sheet) = entry.event.gebiet().and_then(|gebiet| sheets.sheet(gebiet)) {
        sheet.apply(&entry.by, &entry.event);
    }
}
