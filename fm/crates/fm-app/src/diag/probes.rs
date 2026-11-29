//! The parts describe themselves when a report or the panel asks (v5: probes, not plumbing): sync, the Aktion as the device holds it, the
//! street engine. Counts and states only: no ids, names or places.
use crate::core::Core;
use serde_json::json;

pub fn register(core: Core) {
    super::with(|r| {
        r.register_probe("sync", move || {
            core.peek(|i| {
                let d = &i.device;
                json!({
                    "remote": core.is_remote(),
                    "live": d.is_live(),
                    "waiting": d.waiting(),
                    "asking": d.asking(),
                    "cursor": d.cursor(),
                    "sheets_open": d.opened().len(),
                    "online": d.online().len(),
                    "in_lauf": d.lauf().is_some(),
                })
            })
            .unwrap_or_default()
        });
        r.register_probe("aktion", move || {
            core.peek(|i| {
                let w = i.device.world();
                json!({
                    "gebiete": w.gebiete.values().filter(|h| !h.deleted).count(),
                    "gruppen": w.gruppen.values().filter(|h| !h.deleted).count(),
                    "laeufe": w.laeufe.len(),
                    "laeufe_active": crate::model::overview::running(w).len(),
                    "grants": i.device.me().access.grants.len(),
                })
            })
            .unwrap_or_default()
        });
        r.register_probe("engine", move || {
            core.peek(|i| {
                let (held, making, unusable, houses, streets) = i.grounds_held();
                json!({ "gebiete_held": held, "being_made": making, "unusable": unusable, "houses": houses, "street_pieces": streets })
            })
            .unwrap_or_default()
        });
    });
}
