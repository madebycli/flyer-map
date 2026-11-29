//! The MapLibre bridge as typed functions (`js/map.js`). Layers, sources and data cross as JSON text, numbers as numbers.
use js_sys::{Float64Array, Function};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(module = "/js/map.js")]
extern "C" {
    pub type MlMap;

    #[wasm_bindgen(catch)]
    pub async fn load() -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    pub fn create(container: &web_sys::HtmlElement, style: &str, lng: f64, lat: f64, zoom: f64) -> Result<MlMap, JsValue>;
    pub fn on(map: &MlMap, name: &str, callback: &Function);
    pub fn stats(map: &MlMap) -> JsValue;
    pub fn basemap(map: &MlMap, on: bool);
    #[wasm_bindgen(js_name = watchFaults)]
    pub fn watch_faults(map: &MlMap, callback: &Function);
    #[wasm_bindgen(js_name = setStyle)]
    pub fn set_style(map: &MlMap, style: &str);
    pub fn ready(map: &MlMap) -> bool;
    #[wasm_bindgen(js_name = addSource, catch)]
    pub fn add_source(map: &MlMap, id: &str, json: &str) -> Result<(), JsValue>;
    #[wasm_bindgen(js_name = addLayer, catch)]
    pub fn add_layer(map: &MlMap, json: &str) -> Result<(), JsValue>;
    #[wasm_bindgen(js_name = setData)]
    pub fn set_data(map: &MlMap, id: &str, json: &str);
    #[wasm_bindgen(js_name = setState)]
    pub fn set_state(map: &MlMap, source: &str, keys: &str, name: &str, value: &JsValue);
    #[wasm_bindgen(js_name = clearState)]
    pub fn clear_state(map: &MlMap, source: &str);
    pub fn unproject(map: &MlMap, x: f64, y: f64) -> Float64Array;
    pub fn project(map: &MlMap, lng: f64, lat: f64) -> Float64Array;
    pub fn view(map: &MlMap) -> Float64Array;
    /// Does the mouse move the map?
    #[wasm_bindgen(js_name = dragPan)]
    pub fn drag_pan(map: &MlMap, on: bool);
    /// Does one finger move the map? (Two always do.)
    #[wasm_bindgen(js_name = fingerPan)]
    pub fn finger_pan(map: &MlMap, on: bool);

    #[wasm_bindgen(js_name = zoomBy)]
    pub fn zoom_by(map: &MlMap, delta: f64);
    #[wasm_bindgen(js_name = resetNorth)]
    pub fn reset_north(map: &MlMap);
    #[allow(clippy::too_many_arguments)]
    pub fn fit(map: &MlMap, w: f64, s: f64, e: f64, n: f64, top: f64, right: f64, bottom: f64, left: f64, animate: bool);
    #[wasm_bindgen(js_name = flyTo)]
    pub fn fly_to(map: &MlMap, lng: f64, lat: f64, zoom: f64);
    pub fn resize(map: &MlMap);

    pub fn canvas(map: &MlMap) -> web_sys::HtmlElement;
    pub fn size(map: &MlMap) -> Float64Array;
}
