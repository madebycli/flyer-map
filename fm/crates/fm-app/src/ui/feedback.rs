//! How far, and what is the matter (style/23-feedback.css).
use super::icon::{Icon, IconName};
use leptos::prelude::*;

/// What a share is a share of: its colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Meter {
    #[default]
    Primary,
    Done,
    Later,
}

impl Meter {
    fn class(self) -> &'static str {
        match self {
            Meter::Primary => "",
            Meter::Done => " done",
            Meter::Later => " later",
        }
    }
}

/// `part` of `whole` in percent, rounded down so that "100" is only said when it is all; nothing of nothing is 0.
pub fn percent(part: u32, whole: u32) -> u32 {
    if whole == 0 {
        return 0;
    }
    (u64::from(part.min(whole)) * 100 / u64::from(whole)) as u32
}

/// A line that fills. The filled part is a wave while there is still something to do.
#[component]
pub fn Progress(
    #[prop(into)] value: Signal<u32>,
    #[prop(into)] label: Signal<String>,
    #[prop(optional)] meter: Meter,
    #[prop(optional)] thick: bool,
) -> impl IntoView {
    let class = format!("progress{}{}", meter.class(), if thick { " thick" } else { "" });
    view! {
        <div
            class=class
            class:full={move || value.get() >= 100}
            class:flat={move || value.get() == 0 || value.get() >= 100}
            role="progressbar"
            aria-label=move || label.get()
            aria-valuemin="0"
            aria-valuemax="100"
            aria-valuenow=move || value.get().min(100)
            style=move || format!("--value:{}", value.get().min(100))
        >
            <span class="progress-done"></span>
            <span class="progress-rest"></span>
        </div>
    }
}

/// A share as a ring with the number in it.
#[component]
pub fn Ring(#[prop(into)] value: Signal<u32>, #[prop(optional)] meter: Meter) -> impl IntoView {
    view! {
        <span class=format!("ring{}", meter.class()) style=move || format!("--value:{}", value.get().min(100)) aria-hidden="true">
            <span>{move || value.get().min(100)}</span>
        </span>
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BannerKind {
    #[default]
    Notice,
    Error,
    Quiet,
}

/// A line that stays as long as its reason does (offline, no right, a limit).
#[component]
pub fn Banner(
    icon: IconName,
    #[prop(into)] text: Signal<String>,
    #[prop(optional)] kind: BannerKind,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    let class = match kind {
        BannerKind::Notice => "banner",
        BannerKind::Error => "banner error",
        BannerKind::Quiet => "banner quiet",
    };
    view! {
        <div class=class role=if kind == BannerKind::Error { "alert" } else { "status" }>
            <Icon name=icon />
            <span class="grow">{move || text.get()}</span>
            {children.map(|c| c())}
        </div>
    }
}

/// Nothing here yet: what would be here, and how to get it. Children are the way out (a button).
#[component]
pub fn Empty(
    icon: IconName,
    #[prop(into)] title: Signal<String>,
    #[prop(into)] text: Signal<String>,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    view! {
        <div class="empty">
            <span class="shape"><Icon name=icon /></span>
            <h3 class="title-l">{move || title.get()}</h3>
            <p class="body">{move || text.get()}</p>
            {children.map(|c| c())}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::percent;

    #[test]
    fn a_hundred_percent_is_only_said_when_it_is_all() {
        assert_eq!(percent(0, 0), 0);
        assert_eq!(percent(1, 3), 33);
        assert_eq!(percent(199, 200), 99);
        assert_eq!(percent(200, 200), 100);
        assert_eq!(percent(5, 3), 100);
    }
}
