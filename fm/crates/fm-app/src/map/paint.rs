//! Keeping the map's colours in step with the device: what is painted is remembered, and only what changed is sent to MapLibre.
use super::{bridge, layers};
use fm_domain::{Key, Status};
use std::collections::HashMap;
use wasm_bindgen::JsValue;

#[derive(Default)]
pub struct Painted {
    now: HashMap<Key, u8>,
}

impl Painted {
    pub fn forget(&mut self) {
        self.now.clear();
    }

    /// Paint `wanted` (every key of the opened Gebiet with its status). Returns how many keys changed colour.
    pub fn paint(&mut self, map: &bridge::MlMap, wanted: impl Iterator<Item = (Key, Status)>) -> usize {
        let mut groups: [Vec<String>; 4] = Default::default();
        for (key, status) in wanted {
            let code = layers::status_code(status);
            if self.now.get(&key) != Some(&code) {
                groups[usize::from(code)].push(key.as_str().to_string());
                self.now.insert(key, code);
            }
        }
        let mut n = 0;
        for (code, keys) in groups.iter().enumerate() {
            if keys.is_empty() {
                continue;
            }
            n += keys.len();
            let joined = keys.join("\n");
            for source in layers::PAINTED {
                bridge::set_state(map, source, &joined, "s", &JsValue::from(code as u32));
            }
        }
        n
    }
}

/// One feature-state flag (`sel`, `hint`) on one key at a time.
#[derive(Default)]
pub struct Marked {
    on: Option<Key>,
}

impl Marked {
    pub fn set(&mut self, map: &bridge::MlMap, name: &str, key: Option<Key>) {
        if self.on == key {
            return;
        }
        if let Some(old) = self.on.take() {
            for source in [layers::HOUSES, layers::DOTS] {
                bridge::set_state(map, source, old.as_str(), name, &JsValue::FALSE);
            }
        }
        if let Some(new) = &key {
            for source in [layers::HOUSES, layers::DOTS] {
                bridge::set_state(map, source, new.as_str(), name, &JsValue::TRUE);
            }
        }
        self.on = key;
    }

    pub fn forget(&mut self) {
        self.on = None;
    }
}
