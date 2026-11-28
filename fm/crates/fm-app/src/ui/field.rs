//! What people type into and switch (style/22-field.css).
use super::icon::{Icon, IconName};
use leptos::{ev, prelude::*};

/// A text field. The value lives outside; every keystroke is told.
#[component]
pub fn TextField(
    #[prop(into)] label: Signal<String>,
    #[prop(into)] value: Signal<String>,
    #[prop(into)] on_input: Callback<String>,
    #[prop(optional, into)] icon: Option<IconName>,
    #[prop(optional, into)] placeholder: Option<&'static str>,
    /// A line under the field; with `bad` it is the reason.
    #[prop(optional, into)]
    help: Option<Signal<String>>,
    #[prop(optional, into)] bad: Signal<bool>,
    /// Several lines.
    #[prop(optional)]
    area: bool,
    /// A join code: wide letters, upper case.
    #[prop(optional)]
    code: bool,
    #[prop(default = "text")] kind: &'static str,
    #[prop(optional, into)] max: Option<u32>,
    #[prop(optional, into)] on_enter: Option<Callback<()>>,
    /// Take the focus when shown (the one field a sheet is for).
    #[prop(optional)]
    autofocus: bool,
) -> impl IntoView {
    let node = NodeRef::<leptos::html::Input>::new();
    if autofocus {
        Effect::new(move |_| {
            if let Some(el) = node.get() {
                let _ = el.focus();
            }
        });
    }
    let key = move |e: ev::KeyboardEvent| {
        if e.key() == "Enter" && !area {
            if let Some(run) = on_enter {
                run.run(())
            }
        }
    };
    let input = if area {
        view! {
            <textarea rows="3" placeholder=placeholder maxlength=max prop:value=move || value.get() on:input=move |e| on_input.run(event_target_value(&e))></textarea>
        }
        .into_any()
    } else {
        view! {
            <input
                node_ref=node
                type=kind
                placeholder=placeholder
                maxlength=max
                autocomplete="off"
                autocapitalize=if code { "characters" } else { "sentences" }
                spellcheck="false"
                prop:value=move || value.get()
                on:input=move |e| on_input.run(event_target_value(&e))
                on:keydown=key
            />
        }
        .into_any()
    };
    view! {
        <label class=if code { "field code" } else { "field" } class:bad=move || bad.get()>
            <span class=if area { "field-box area" } else { "field-box" }>
                {icon.map(|name| view! { <Icon name=name /> })}
                <span class="field-in">
                    <span class="field-label">{move || label.get()}</span>
                    {input}
                </span>
            </span>
            {help.map(|h| view! { <span class="field-help">{move || h.get()}</span> })}
        </label>
    }
}

/// On or off, with words in front of it. The whole line is the control.
#[component]
pub fn Switch(
    #[prop(into)] label: Signal<String>,
    #[prop(optional, into)] support: Option<Signal<String>>,
    #[prop(into)] on: Signal<bool>,
    #[prop(into)] on_change: Callback<bool>,
) -> impl IntoView {
    view! {
        <li>
            <button type="button" class="list-item state" class:two=support.is_some() role="switch" aria-checked=move || on.get().to_string() on:click=move |_| on_change.run(!on.get_untracked())>
                <span class="list-text">
                    <span class="list-headline">{move || label.get()}</span>
                    {support.map(|s| view! { <span class="list-support">{move || s.get()}</span> })}
                </span>
                <span class="switch" aria-checked=move || on.get().to_string()></span>
            </button>
        </li>
    }
}

/// A number on a line. `value`, `min` and `max` in steps of `step`.
#[component]
pub fn Slider(
    #[prop(into)] label: Signal<String>,
    #[prop(into)] value: Signal<f64>,
    #[prop(into)] on_change: Callback<f64>,
    #[prop(default = 0.0)] min: f64,
    #[prop(default = 100.0)] max: f64,
    #[prop(default = 1.0)] step: f64,
) -> impl IntoView {
    let at = move || format!("--at:{:.2}%", share(value.get(), min, max));
    view! {
        <input
            type="range"
            class="slider"
            aria-label=move || label.get()
            min=min
            max=max
            step=step
            style=at
            prop:value=move || value.get()
            on:input=move |e| {
                if let Ok(v) = event_target_value(&e).parse::<f64>() {
                    on_change.run(v)
                }
            }
        />
    }
}

/// Where `value` is between `min` and `max`, in percent.
pub fn share(value: f64, min: f64, max: f64) -> f64 {
    if max <= min {
        return 0.0;
    }
    ((value - min) / (max - min) * 100.0).clamp(0.0, 100.0)
}

/// A few places of the same kind; one is shown.
#[component]
pub fn Tabs<T>(
    options: Vec<(T, &'static str, Option<IconName>)>,
    #[prop(into)] value: Signal<T>,
    #[prop(into)] on_change: Callback<T>,
    #[prop(into)] label: &'static str,
) -> impl IntoView
where
    T: Clone + PartialEq + Send + Sync + 'static,
{
    view! {
        <div class="tabs" role="tablist" aria-label=label>
            {options
                .into_iter()
                .map(|(option, words, icon)| {
                    let is = option.clone();
                    view! {
                        <button type="button" role="tab" class="tab state" aria-selected=move || value.with(|v| *v == is).to_string() on:click=move |_| on_change.run(option.clone())>
                            {icon.map(|name| view! { <Icon name=name /> })}
                            <span>{words}</span>
                        </button>
                    }
                })
                .collect_view()}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::share;

    #[test]
    fn the_share_of_a_slider_stays_between_nothing_and_all() {
        assert_eq!(share(5.0, 0.0, 10.0), 50.0);
        assert_eq!(share(-1.0, 0.0, 10.0), 0.0);
        assert_eq!(share(11.0, 0.0, 10.0), 100.0);
        assert_eq!(share(1.0, 3.0, 3.0), 0.0);
    }
}
