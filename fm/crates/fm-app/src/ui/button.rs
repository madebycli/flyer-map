//! Buttons (style/10-button.css). A [`Button`] has words and maybe an icon, an [`IconButton`] is an icon with a name for assistive
//! technology. Both can be toggles: `pressed` says so, and the stylesheet changes colour and shape from `aria-pressed`.
use super::{
    icon::{Icon, IconName},
    loading::{Loading, LoadingSize},
};
use leptos::prelude::*;

/// The colour style: how loud the button is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    /// A quiet surface with coloured words.
    #[default]
    Plain,
    /// The one thing this place is for.
    Filled,
    Tonal,
    Elevated,
    Outlined,
    /// Words only.
    Text,
    /// Deleting, ending.
    Danger,
    /// The three statuses of the map.
    Done,
    Later,
    Nope,
}

impl Tone {
    pub fn class(self) -> &'static str {
        match self {
            Tone::Plain => "",
            Tone::Filled => " filled",
            Tone::Tonal => " tonal",
            Tone::Elevated => " elevated",
            Tone::Outlined => " outlined",
            Tone::Text => " text",
            Tone::Danger => " danger",
            Tone::Done => " done",
            Tone::Later => " later",
            Tone::Nope => " nope",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Size {
    Xs,
    #[default]
    S,
    M,
    L,
    Xl,
}

impl Size {
    pub fn class(self) -> &'static str {
        match self {
            Size::Xs => " xs",
            Size::S => "",
            Size::M => " m",
            Size::L => " l",
            Size::Xl => " xl",
        }
    }
}

/// How wide an icon button is against its height.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Width {
    Narrow,
    #[default]
    Even,
    Wide,
}

fn pressed_attr(pressed: Option<Signal<bool>>) -> impl Fn() -> Option<&'static str> + Copy {
    move || pressed.map(|p| if p.get() { "true" } else { "false" })
}

#[component]
pub fn Button(
    #[prop(into)] label: Signal<String>,
    #[prop(optional)] tone: Tone,
    #[prop(optional)] size: Size,
    #[prop(optional, into)] icon: Option<IconName>,
    /// The other resting shape: square corners, round when selected.
    #[prop(optional)]
    square: bool,
    /// As wide as the place allows.
    #[prop(optional)]
    block: bool,
    /// A toggle; the signal says whether it is on.
    #[prop(optional, into)]
    pressed: Option<Signal<bool>>,
    #[prop(optional, into)] disabled: Signal<bool>,
    /// Something is under way: the icon gives way to the loading shape and the button does not take another press.
    #[prop(optional, into)]
    busy: Signal<bool>,
    #[prop(into)] on_click: Callback<()>,
) -> impl IntoView {
    let class = format!("btn state{}{}{}{}", tone.class(), size.class(), if square { " square" } else { "" }, if block { " block" } else { "" });
    view! {
        <button
            type="button"
            class=class
            aria-pressed=pressed_attr(pressed)
            aria-busy=move || busy.get().then_some("true")
            disabled=move || disabled.get()
            on:click=move |_| {
                if !busy.get_untracked() {
                    on_click.run(())
                }
            }
        >
            {move || {
                if busy.get() {
                    Some(view! { <Loading size=LoadingSize::Small /> }.into_any())
                } else {
                    icon.map(|name| view! { <Icon name=name /> }.into_any())
                }
            }}
            <span>{move || label.get()}</span>
        </button>
    }
}

#[component]
pub fn IconButton(
    #[prop(into)] icon: Signal<IconName>,
    /// The accessible name, also the tooltip.
    #[prop(into)]
    label: Signal<String>,
    #[prop(optional)] tone: Tone,
    #[prop(optional)] size: Size,
    #[prop(optional)] width: Width,
    #[prop(optional)] square: bool,
    #[prop(optional, into)] pressed: Option<Signal<bool>>,
    #[prop(optional, into)] disabled: Signal<bool>,
    /// A small number or dot at the corner (what waits behind this button).
    #[prop(optional, into)]
    badge: Option<Signal<u32>>,
    #[prop(into)] on_click: Callback<()>,
) -> impl IntoView {
    let width = match width {
        Width::Narrow => " narrow",
        Width::Even => "",
        Width::Wide => " wide",
    };
    let class = format!("btn state icon-only{}{}{width}{}", tone.class(), size.class(), if square { " square" } else { "" });
    view! {
        <button
            type="button"
            class=class
            aria-label=move || label.get()
            title=move || label.get()
            aria-pressed=pressed_attr(pressed)
            disabled=move || disabled.get()
            on:click=move |_| on_click.run(())
        >
            <Icon name=icon />
            {badge.map(|n| view! { <span class="badge corner" hidden=move || n.get() == 0>{move || n.get()}</span> })}
        </button>
    }
}

/// Buttons side by side that give way to the one being pressed. `hug`: each as wide as its words; otherwise they share the width.
#[component]
pub fn ButtonGroup(#[prop(optional)] hug: bool, #[prop(optional, into)] label: Option<&'static str>, children: Children) -> impl IntoView {
    view! { <div class=if hug { "btn-group hug" } else { "btn-group" } role="group" aria-label=label>{children()}</div> }
}

/// One of a few: a connected group. The chosen part rounds all of its corners.
#[component]
pub fn Choice<T, L>(
    /// What can be chosen: value, words, and maybe an icon.
    options: Vec<(T, L, Option<IconName>)>,
    #[prop(into)] value: Signal<T>,
    #[prop(into)] on_change: Callback<T>,
    #[prop(into)] label: &'static str,
    #[prop(optional)] size: Size,
    /// The quiet colour for the chosen part (a setting, not an action).
    #[prop(optional)]
    tonal: bool,
) -> impl IntoView
where
    T: Clone + PartialEq + Send + Sync + 'static,
    L: Into<String>,
{
    let class = format!("btn state{}", size.class());
    view! {
        <div class=if tonal { "btn-group connected tonal" } else { "btn-group connected" } role="radiogroup" aria-label=label>
            {options
                .into_iter()
                .map(|(option, words, icon)| {
                    let (checked, pressed) = (option.clone(), option.clone());
                    view! {
                        <button
                            type="button"
                            role="radio"
                            class=class.clone()
                            aria-checked=move || value.with(|v| *v == checked).to_string()
                            aria-pressed=move || value.with(|v| *v == pressed).to_string()
                            on:click=move |_| on_change.run(option.clone())
                        >
                            {icon.map(|name| view! { <Icon name=name /> })}
                            <span>{Into::<String>::into(words)}</span>
                        </button>
                    }
                })
                .collect_view()}
        </div>
    }
}
