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
