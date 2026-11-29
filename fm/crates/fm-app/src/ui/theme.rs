//! Light or dark. The choice is an attribute on the root element; the tokens do the rest.
use leptos::prelude::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    /// What the device says.
    #[default]
    System,
    Light,
    Dark,
}

impl Theme {
    pub fn as_str(self) -> &'static str {
        match self {
            Theme::System => "system",
            Theme::Light => "light",
            Theme::Dark => "dark",
        }
    }

    pub fn parse(text: &str) -> Theme {
        match text {
            "light" => Theme::Light,
            "dark" => Theme::Dark,
            _ => Theme::System,
        }
    }

    /// Whether this choice is dark on a device that asks for `device_dark`.
    pub fn is_dark(self, device_dark: bool) -> bool {
        match self {
            Theme::System => device_dark,
            Theme::Light => false,
            Theme::Dark => true,
        }
    }
}

/// Where the choice is kept on the device.
pub const KEY: &str = "fm-theme";

/// The choice as stored, unless the address asks for one (`?hell`, `?dunkel`: for looking at the design).
pub fn stored() -> Theme {
    let asked = window().location().search().unwrap_or_default();
    if asked.contains("dunkel") {
        return Theme::Dark;
    }
    if asked.contains("hell") {
        return Theme::Light;
    }
    let kept = window().local_storage().ok().flatten().and_then(|s| s.get_item(KEY).ok().flatten());
    Theme::parse(&kept.unwrap_or_default())
}

fn device_dark() -> bool {
    window().match_media("(prefers-color-scheme: dark)").ok().flatten().is_some_and(|m| m.matches())
}

/// Put the choice on the root element; answers whether it is dark now.
pub fn apply(theme: Theme) -> bool {
    let dark = theme.is_dark(device_dark());
    if let Some(root) = document().document_element() {
        let _ = root.set_attribute("data-theme", if dark { "dark" } else { "light" });
    }
    dark
}

/// The accent colour (Plan 064 P1, as v5): a hue, or the green of Flyer Map. Kept on the device.
pub const ACCENT_KEY: &str = "fm-accent";

/// The hues offered (name, hue); the first is the green of Flyer Map itself.
pub const ACCENTS: [(&str, Option<u16>); 6] =
    [("Grün", None), ("Blau", Some(218)), ("Violett", Some(272)), ("Pink", Some(330)), ("Rot", Some(356)), ("Orange", Some(26))];

pub fn stored_accent() -> Option<u16> {
    window().local_storage().ok().flatten().and_then(|s| s.get_item(ACCENT_KEY).ok().flatten()).and_then(|v| v.parse::<u16>().ok()).filter(|h| *h < 360)
}

/// Put the accent on the root element (the tokens derive the colours from the hue) and keep it.
pub fn apply_accent(hue: Option<u16>) {
    if let Some(root) = document().document_element() {
        match hue {
            Some(h) => {
                let _ = root.set_attribute("data-accent", "");
                let _ = wasm_bindgen::JsCast::unchecked_ref::<web_sys::HtmlElement>(&root).style().set_property("--ah", &h.to_string());
            }
            None => {
                let _ = root.remove_attribute("data-accent");
            }
        }
    }
    if let Ok(Some(store)) = window().local_storage() {
        let _ = match hue {
            Some(h) => store.set_item(ACCENT_KEY, &h.to_string()),
            None => store.remove_item(ACCENT_KEY),
        };
    }
}

/// The hue of a colour written as `#rrggbb` (what a colour field gives).
pub fn hue_of(hex: &str) -> Option<u16> {
    let h = hex.strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    let c = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok().map(|v| f64::from(v) / 255.0);
    let (r, g, b) = (c(0)?, c(2)?, c(4)?);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    if d < 1e-9 {
        return Some(0);
    }
    let hue = if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    Some(hue.round() as u16 % 360)
}

#[cfg(test)]
mod tests {
    use super::Theme;

    #[test]
    fn a_colour_field_gives_its_hue() {
        assert_eq!(super::hue_of("#ff0000"), Some(0));
        assert_eq!(super::hue_of("#00ff00"), Some(120));
        assert_eq!(super::hue_of("#0000ff"), Some(240));
        assert_eq!(super::hue_of("#808080"), Some(0));
        assert_eq!(super::hue_of("#3366cc"), Some(220));
        assert_eq!(super::hue_of("nope"), None);
    }

    #[test]
    fn the_device_decides_only_when_asked() {
        assert!(Theme::System.is_dark(true));
        assert!(!Theme::System.is_dark(false));
        assert!(!Theme::Light.is_dark(true));
        assert!(Theme::Dark.is_dark(false));
        assert_eq!(Theme::parse(Theme::Dark.as_str()), Theme::Dark);
        assert_eq!(Theme::parse("?"), Theme::System);
    }
}
