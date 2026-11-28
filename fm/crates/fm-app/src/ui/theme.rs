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

#[cfg(test)]
mod tests {
    use super::Theme;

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
