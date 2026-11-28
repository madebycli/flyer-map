//! The background thread of the browser app (`web/derive-worker.js` loads it in a Web Worker). It turns the raw data of a cell into the
//! sealed bytes of its piece: parsing the answer, the street engine and the hash are the heavy part of drawing a Gebiet, and none of it
//! may hold up the map. Only bytes go in and out; what the bytes mean stays in `fm-maps`.
use fm_domain::map::CellId;
use wasm_bindgen::prelude::*;

/// The sealed piece of a cell from the source's answer (the bytes of an Overpass JSON answer).
#[wasm_bindgen]
pub fn derive(answer: &[u8], x: i32, y: i32) -> Result<Vec<u8>, JsError> {
    sealed(answer, CellId { x, y }).map_err(|e| JsError::new(&e))
}

/// The sealed piece of a cell of the made-up source (the try-out Aktion).
#[wasm_bindgen]
pub fn made_up(x: i32, y: i32) -> Result<Vec<u8>, JsError> {
    let cell = CellId { x, y };
    fm_maps::derive(&fm_maps::made_up::for_cell(cell), cell).map(|p| p.bytes()).map_err(|e| JsError::new(&format!("{e:?}")))
}

/// The name of bytes (their SHA-256), so the main thread need not hash them again.
#[wasm_bindgen]
pub fn name_of(bytes: &[u8]) -> String {
    fm_maps::name_of(bytes)
}

fn sealed(answer: &[u8], cell: CellId) -> Result<Vec<u8>, String> {
    let answer: serde_json::Value = serde_json::from_slice(answer).map_err(|_| "unreadable answer".to_string())?;
    fm_maps::derive(&answer, cell).map(|p| p.bytes()).map_err(|e| format!("{e:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_bytes_as_on_the_main_thread() {
        let cell = CellId::of([13.01, 51.21]);
        let answer = fm_maps::made_up::for_cell(cell);
        let here = sealed(answer.to_string().as_bytes(), cell).unwrap();
        assert_eq!(here, fm_maps::derive(&answer, cell).unwrap().bytes());
        assert_eq!(made_up(cell.x, cell.y).unwrap(), here);
        assert_eq!(fm_maps::Piece::read(&here, &name_of(&here)).unwrap().cell, cell);
    }

    #[test]
    fn an_unreadable_answer_is_refused() {
        assert!(sealed(b"<html>busy</html>", CellId { x: 1, y: 1 }).is_err());
    }
}
