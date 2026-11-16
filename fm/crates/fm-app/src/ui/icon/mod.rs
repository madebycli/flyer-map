//! Icons: inline SVG that takes its colour from the text around it. The control carries the name; the icon itself is hidden from
//! assistive technology.
mod define;
mod table;

pub use table::IconName;

use leptos::prelude::*;

#[component]
pub fn Icon(
    /// A fixed icon, or one that follows a signal.
    #[prop(into)]
    name: Signal<IconName>,
) -> impl IntoView {
    view! { <svg class="icon" viewBox="0 0 24 24" aria-hidden="true" focusable="false" inner_html=move || name.get().markup()></svg> }
}
