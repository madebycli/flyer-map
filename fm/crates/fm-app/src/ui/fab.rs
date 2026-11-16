//! The floating action button and the menu it can open into (style/12-fab.css), and the toolbar.
use super::icon::{Icon, IconName};
use leptos::prelude::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FabSize {
    #[default]
    S,
    M,
    L,
}

/// The colour of a FAB: the container colours of the scheme, or one of the three statuses of the map.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FabTone {
    #[default]
    Container,
    Primary,
    Secondary,
    Tertiary,
    Done,
    Later,
    Nope,
}

impl FabTone {
    pub fn class(self) -> &'static str {
        match self {
            FabTone::Container => "",
            FabTone::Primary => " primary",
            FabTone::Secondary => " secondary",
            FabTone::Tertiary => " tertiary",
            FabTone::Done => " done",
            FabTone::Later => " later",
            FabTone::Nope => " nope",
        }
    }
}

fn fab_class(size: FabSize, tone: FabTone) -> String {
    let size = match size {
        FabSize::S => "",
        FabSize::M => " m",
        FabSize::L => " l",
    };
    format!("fab state{size}{}", tone.class())
}

#[component]
pub fn Fab(
    #[prop(into)] icon: Signal<IconName>,
    /// The accessible name; shown next to the icon when `extended`.
    #[prop(into)]
    label: Signal<String>,
    #[prop(optional)] size: FabSize,
    #[prop(optional, into)] tone: Signal<FabTone>,
    #[prop(optional, into)] extended: Signal<bool>,
    #[prop(into)] on_click: Callback<()>,
) -> impl IntoView {
    view! {
        <button type="button" class=move || fab_class(size, tone.get()) aria-label=move || label.get() title=move || label.get() on:click=move |_| on_click.run(())>
            <Icon name=icon />
            {move || extended.get().then(|| view! { <span>{move || label.get()}</span> })}
        </button>
    }
}

/// One choice of a [`FabMenu`].
#[derive(Clone)]
pub struct FabChoice {
    pub icon: IconName,
    pub label: &'static str,
    /// The choice that is in effect now.
    pub current: Signal<bool>,
    pub on_pick: Callback<()>,
}

/// A FAB that opens into its choices. Closed, it shows `icon` (what is in effect); open, it is the round close button and the choices rise
/// above it one after the other.
#[component]
pub fn FabMenu(
    #[prop(into)] icon: Signal<IconName>,
    #[prop(into)] label: Signal<String>,
    choices: Vec<FabChoice>,
    open: RwSignal<bool>,
    #[prop(optional)] size: FabSize,
    #[prop(optional, into)] tone: Signal<FabTone>,
    /// The menu stands at the start edge (for the left hand).
    #[prop(optional, into)]
    start: Signal<bool>,
) -> impl IntoView {
    let count = choices.len();
    view! {
        <div class="fab-menu" class:open=move || open.get() class:start=move || start.get()>
            <ul class="fab-menu-list" role="menu" aria-label=move || label.get()>
                {choices
                    .into_iter()
                    .enumerate()
                    .map(|(i, choice)| {
                        // the one next to the button comes first
                        let order = count - 1 - i;
                        view! {
                            <li role="none">
                                <button
                                    type="button"
                                    role="menuitemradio"
                                    class="fab-menu-item state"
                                    style=format!("--i:{order}")
                                    aria-checked=move || choice.current.get().to_string()
                                    aria-current=move || choice.current.get().then_some("true")
                                    tabindex=move || if open.get() { "0" } else { "-1" }
                                    on:click=move |_| {
                                        open.set(false);
                                        choice.on_pick.run(())
                                    }
                                >
                                    <Icon name=choice.icon />
                                    <span>{choice.label}</span>
                                </button>
                            </li>
                        }
                    })
                    .collect_view()}
            </ul>
            <button
                type="button"
                class=move || fab_class(size, tone.get())
                aria-label=move || if open.get() { "Schließen".to_string() } else { label.get() }
                aria-haspopup="menu"
                aria-expanded=move || open.get().to_string()
                on:click=move |_| open.update(|o| *o = !*o)
            >
                <Icon name=Signal::derive(move || if open.get() { IconName::Close } else { icon.get() }) />
            </button>
        </div>
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolbarKind {
    /// A pill floating over the content.
    #[default]
    Floating,
    /// Floating, standing upright at a side.
    Upright,
    /// Along the bottom edge, full width.
    Docked,
}

/// A few tools that belong together. `vibrant`: on the primary container, for the tools of the task at hand.
#[component]
pub fn Toolbar(#[prop(optional)] kind: ToolbarKind, #[prop(optional)] vibrant: bool, #[prop(into)] label: &'static str, children: Children) -> impl IntoView {
    let kind = match kind {
        ToolbarKind::Floating => "",
        ToolbarKind::Upright => " upright",
        ToolbarKind::Docked => " docked",
    };
    view! { <div class=format!("toolbar{kind}{}", if vibrant { " vibrant" } else { "" }) role="toolbar" aria-label=label>{children()}</div> }
}

#[component]
pub fn ToolbarSep() -> impl IntoView {
    view! { <span class="toolbar-sep" aria-hidden="true"></span> }
}
