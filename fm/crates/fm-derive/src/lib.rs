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

/// A Gebiet from the bytes of its pieces, checked against their names and cut to its outline: what the map draws, as JSON
/// `{ "field": …, "engine": … }`. The pieces are `bytes` one after the other, `lens` long each, named by `names` (JSON list);
/// `ring` is the outline (JSON). Only the small result goes back: a cell may hold thousands of houses, a Gebiet a few dozen.
#[wasm_bindgen]
pub fn ground(names: &str, lens: &[u32], bytes: &[u8], ring: &str) -> Result<String, JsError> {
    opened(names, lens, bytes, ring).map_err(|e| JsError::new(&e))
}

fn opened(names: &str, lens: &[u32], bytes: &[u8], ring: &str) -> Result<String, String> {
    let names: Vec<String> = serde_json::from_str(names).map_err(|_| "names")?;
    let ring: Vec<[f64; 2]> = serde_json::from_str(ring).map_err(|_| "ring")?;
    if names.len() != lens.len() || lens.iter().map(|&n| n as usize).sum::<usize>() != bytes.len() {
        return Err("lengths".into());
    }
    let mut at = 0;
    let mut named = Vec::with_capacity(names.len());
    for (name, &len) in names.iter().zip(lens) {
        named.push((name.as_str(), &bytes[at..at + len as usize]));
        at += len as usize;
    }
    let (field, engine) = fm_maps::ground(&named, &ring).map_err(|e| format!("{e:?}"))?;
    Ok(serde_json::json!({ "field": field, "engine": engine }).to_string())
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
    fn a_gebiet_comes_back_small_and_only_from_pieces_that_are_what_their_names_say() {
        let cell = CellId::of([13.01, 51.21]);
        let piece = made_up(cell.x, cell.y).unwrap();
        let name = name_of(&piece);
        let b = cell.bounds();
        let (w, s, dx, dy) = (b[0], b[1], (b[2] - b[0]) / 10.0, (b[3] - b[1]) / 10.0);
        let ring = vec![[w + dx, s + dy], [w + 3.0 * dx, s + dy], [w + 3.0 * dx, s + 3.0 * dy], [w + dx, s + 3.0 * dy], [w + dx, s + dy]];
        let ring_json = serde_json::to_string(&ring).unwrap();
        let names = serde_json::to_string(&[&name]).unwrap();
        let out: serde_json::Value = serde_json::from_str(&opened(&names, &[piece.len() as u32], &piece, &ring_json).unwrap()).unwrap();
        let field: fm_field::Field = serde_json::from_value(out["field"].clone()).unwrap();
        let whole = fm_maps::Piece::read(&piece, &name).unwrap();
        assert_eq!(field, fm_maps::assemble(std::slice::from_ref(&whole), &ring), "the same as on the main thread");
        assert!(!field.houses.is_empty() && field.houses.len() * 10 < whole.houses.len(), "and much smaller than the cell");
        let mut bad = piece.clone();
        bad[10] ^= 1;
        assert!(opened(&names, &[bad.len() as u32], &bad, &ring_json).is_err(), "bytes that are not what their name says are refused");
        assert!(opened(&names, &[3], &piece, &ring_json).is_err(), "lengths that do not add up are refused");
    }

    #[test]
    fn an_unreadable_answer_is_refused() {
        assert!(sealed(b"<html>busy</html>", CellId { x: 1, y: 1 }).is_err());
    }
}
