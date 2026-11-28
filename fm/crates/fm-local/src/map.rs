//! The map side of the try-out Aktion: where raw data comes from (the made-up place of `fm_maps::made_up`, in place of Overpass) and where
//! pieces are kept by their name (in place of R2). As at the real edge, a piece is taken only when its bytes are what its name says.
use crate::Local;
use fm_domain::{map::CellId, Gebiet, Reason};
use fm_field::Field;
use fm_maps::{assemble, name_of, Piece};

impl Local {
    /// What the source answers for a cell.
    pub fn source(&self, cell: CellId) -> serde_json::Value {
        fm_maps::made_up::for_cell(cell)
    }

    /// Keep a piece; its name is that of its bytes. Bytes that are no piece are refused.
    pub fn upload(&mut self, bytes: Vec<u8>) -> Result<String, Reason> {
        let name = name_of(&bytes);
        Piece::read(&bytes, &name).map_err(|_| Reason::BadValue)?;
        self.pieces.insert(name.clone(), bytes);
        Ok(name)
    }

    /// Keep a piece the background thread of this device made and named: the try-out server lives on the device, and the check of
    /// [`Local::upload`] (that the bytes are a piece and what the name says) is done there, off the thread the map runs on.
    pub fn keep_made_here(&mut self, name: String, bytes: Vec<u8>) {
        self.pieces.insert(name, bytes);
    }

    /// A piece by its name.
    pub fn piece(&self, name: &str) -> Option<&[u8]> {
        self.pieces.get(name).map(Vec::as_slice)
    }

    /// The houses and streets of a Gebiet from the pieces it pinned; `None` while it has none (or one is not kept).
    pub fn pinned_field(&self, gebiet: &Gebiet) -> Option<Field> {
        let map = gebiet.map.as_ref()?;
        let pieces: Option<Vec<Piece>> = map.pins.iter().map(|p| Piece::read(self.piece(&p.name)?, &p.name).ok()).collect();
        Some(assemble(&pieces?, &gebiet.ring))
    }
}
