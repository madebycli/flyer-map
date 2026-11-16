//! Rows, chips and the small signs on them (style/20-surface.css). Cards are plain elements with the class `card`.
use super::icon::{Icon, IconName};
use leptos::prelude::*;

/// What stands in front of a row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lead {
    #[default]
    None,
    Icon(IconName),
    /// An icon on the primary container: the row is about something of one's own.
    Primary(IconName),
    /// An icon on the tertiary container: something that wants attention.
    Tertiary(IconName),
}

/// A row of a list. With `on_click` it is a button; `selected` rounds it out of the stack. Children stand at the end (a number, a switch).
#[component]
pub fn Row(
    #[prop(into)] headline: Signal<String>,
    #[prop(optional, into)] support: Option<Signal<String>>,
    #[prop(optional)] lead: Lead,
    #[prop(optional, into)] selected: Signal<bool>,
    #[prop(optional, into)] on_click: Option<Callback<()>>,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    let lead = match lead {
        Lead::None => None,
        Lead::Icon(name) => Some(view! { <span class="list-lead"><Icon name=name /></span> }),
        Lead::Primary(name) => Some(view! { <span class="list-lead primary"><Icon name=name /></span> }),
        Lead::Tertiary(name) => Some(view! { <span class="list-lead tertiary"><Icon name=name /></span> }),
    };
    let two = support.is_some();
    let inner = view! {
        {lead}
        <span class="list-text">
            <span class="list-headline">{move || headline.get()}</span>
            {support.map(|s| view! { <span class="list-support">{move || s.get()}</span> })}
        </span>
        {children.map(|c| view! { <span class="list-trail">{c()}</span> })}
    };
    let class = if two { "list-item two" } else { "list-item" };
    match on_click {
        Some(on_click) => view! {
            <li>
                <button type="button" class=format!("{class} state") aria-current=move || selected.get().then_some("true") on:click=move |_| on_click.run(())>
                    {inner}
                </button>
            </li>
        }
        .into_any(),
        None => view! { <li class=class aria-current=move || selected.get().then_some("true")>{inner}</li> }.into_any(),
    }
}

/// A stack of rows that belong together.
#[component]
pub fn List(#[prop(optional, into)] heading: Option<Signal<String>>, children: Children) -> impl IntoView {
    view! {
        {heading.map(|h| view! { <h3 class="list-heading">{move || h.get()}</h3> })}
        <ul class="list">{children()}</ul>
    }
}

/// A small fact, or with `on_click` a filter that can be on or off.
#[component]
pub fn Chip(
    #[prop(into)] label: Signal<String>,
    #[prop(optional, into)] icon: Option<IconName>,
    #[prop(optional, into)] selected: Signal<bool>,
    #[prop(optional, into)] on_click: Option<Callback<()>>,
) -> impl IntoView {
    let inner = view! {
        {icon.map(|name| view! { <Icon name=name /> })}
        <span>{move || label.get()}</span>
    };
    match on_click {
        Some(on_click) => view! {
            <button type="button" class="chip state" aria-pressed=move || selected.get().to_string() on:click=move |_| on_click.run(())>
                {inner}
            </button>
        }
        .into_any(),
        None => view! { <span class="chip tonal">{inner}</span> }.into_any(),
    }
}

/// A person as two letters on a round ground.
#[component]
pub fn Avatar(#[prop(into)] name: Signal<String>) -> impl IntoView {
    view! { <span class="avatar" aria-hidden="true">{move || initials(&name.get())}</span> }
}

/// The first letters of the first two words, upper case.
pub fn initials(name: &str) -> String {
    name.split_whitespace().filter_map(|w| w.chars().next()).take(2).flat_map(char::to_uppercase).collect()
}

#[cfg(test)]
mod tests {
    use super::initials;

    #[test]
    fn initials_are_the_first_letters_of_two_words() {
        assert_eq!(initials("anna schmidt"), "AS");
        assert_eq!(initials("  ben "), "B");
        assert_eq!(initials("Özlem von Ün"), "ÖV");
        assert_eq!(initials(""), "");
    }
}
