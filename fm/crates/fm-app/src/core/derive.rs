//! Deriving the piece of a cell on the background thread (`fm-derive` in a Web Worker): the street engine runs there, the map keeps
//! moving. Where a browser has no worker the same derivation runs here, so the result never depends on it.
use fm_domain::map::CellId;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(module = "/js/derive.js")]
extern "C" {
    fn supported() -> bool;
    #[wasm_bindgen(catch, js_name = derive)]
    async fn derive_there(answer: Option<js_sys::Uint8Array>, x: i32, y: i32) -> Result<JsValue, JsValue>;
}

/// The sealed bytes of the piece of `cell` and their name. `answer`: the bytes of the source's answer; `None` for the made-up source.
pub async fn sealed(answer: Option<&[u8]>, cell: CellId) -> Result<(Vec<u8>, String), ()> {
    if !supported() {
        return here(answer, cell);
    }
    let got = derive_there(answer.map(js_sys::Uint8Array::from), cell.x, cell.y).await.map_err(|_| ())?;
    let bytes = js_sys::Reflect::get(&got, &"bytes".into()).map_err(|_| ())?;
    let name = js_sys::Reflect::get(&got, &"name".into()).ok().and_then(|n| n.as_string()).ok_or(())?;
    Ok((js_sys::Uint8Array::new(&bytes).to_vec(), name))
}

fn here(answer: Option<&[u8]>, cell: CellId) -> Result<(Vec<u8>, String), ()> {
    let answer = match answer {
        Some(bytes) => serde_json::from_slice(bytes).map_err(|_| ())?,
        None => fm_maps::made_up::for_cell(cell),
    };
    let (bytes, name) = fm_maps::derive(&answer, cell).map_err(|_| ())?.seal();
    Ok((bytes, name))
}
