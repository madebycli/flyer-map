//! Deriving the piece of a cell on the background thread (`fm-derive` in a Web Worker): the street engine runs there, the map keeps
//! moving. Where a browser has no worker the same derivation runs here, so the result never depends on it.
use fm_domain::map::CellId;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(module = "/js/derive.js")]
extern "C" {
    fn supported() -> bool;
    #[wasm_bindgen(catch, js_name = derive)]
    async fn derive_there(answer: Option<js_sys::Uint8Array>, x: i32, y: i32) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch, js_name = ground)]
    async fn ground_there(names: &str, ring: &str, pieces: js_sys::Array) -> Result<JsValue, JsValue>;
}

/// A Gebiet from the bytes of its pieces, each checked against its name, cut to its outline; with the derivation that made them. The
/// pieces of a cell can be megabytes, the Gebiet a few dozen houses: the reading and cutting run on the background thread, only the
/// small result comes back.
pub async fn ground(named: &[(String, std::rc::Rc<Vec<u8>>)], ring: &[[f64; 2]]) -> Result<(fm_field::Field, String), ()> {
    if !supported() {
        let pieces: Vec<(&str, &[u8])> = named.iter().map(|(n, b)| (n.as_str(), b.as_slice())).collect();
        return fm_maps::ground(&pieces, ring).map_err(|_| ());
    }
    let names = serde_json::to_string(&named.iter().map(|(n, _)| n).collect::<Vec<_>>()).map_err(|_| ())?;
    let ring = serde_json::to_string(ring).map_err(|_| ())?;
    let pieces = js_sys::Array::new();
    for (_, bytes) in named {
        pieces.push(&js_sys::Uint8Array::from(bytes.as_slice()));
    }
    let text = ground_there(&names, &ring, pieces).await.map_err(|_| ())?.as_string().ok_or(())?;
    let mut v: serde_json::Value = serde_json::from_str(&text).map_err(|_| ())?;
    let engine = v["engine"].as_str().unwrap_or_default().to_string();
    Ok((serde_json::from_value(v["field"].take()).map_err(|_| ())?, engine))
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
