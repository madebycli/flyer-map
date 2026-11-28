//! The first screen: what the app is, trying it out as one of four roles, or joining with an invitation.
use crate::{core::Core, model::words, ui::*};
use fm_local::Persona;
use fm_rights::Role;
use leptos::prelude::*;

fn about(p: Persona) -> (Role, &'static str, IconName) {
    match p {
        Persona::Admin => (Role::Admin, "Gebiete zeichnen, Gruppen und Zugänge verwalten, alles sehen", IconName::Shield),
        Persona::Lead => (Role::Lead, "Die Gruppe Nord führen: Gebiete, Läufe, Leute einladen", IconName::Flag),
        Persona::Member => (Role::Member, "In den Gebieten der Gruppe Nord verteilen und markieren", IconName::Tap),
        Persona::Viewer => (Role::Viewer, "Zusehen, wie weit alles ist, ohne etwas zu ändern", IconName::Eye),
    }
}

/// A join code: six letters or digits (the ones that cannot be confused).
pub fn is_code(code: &str) -> bool {
    code.len() == 6 && code.chars().all(|c| "ABCDEFGHJKLMNPQRSTUVWXYZ23456789".contains(c))
}

#[component]
pub fn Start(core: Core) -> impl IntoView {
    let code = RwSignal::new(String::new());
    let tried = RwSignal::new(false);
    let join = move || {
        tried.set(true);
    };
    view! {
        <main class="start">
            <section class="start-hero">
                <span class="start-mark" aria-hidden="true"><Icon name=IconName::MapPin /></span>
                <h1 class="display">"Flyer Map"</h1>
                <p class="body-l muted">"Die Karte für das Verteilen von Tür zu Tür: wer wo war, was noch fehlt, und wer gerade unterwegs ist."</p>
            </section>
            <section class="start-card">
                <h2 class="title-l">"Ausprobieren"</h2>
                <p class="body muted">"Eine Probe-Aktion mit erfundener Stadt, die nur auf diesem Gerät läuft. Andere sind schon unterwegs."</p>
                <ul class="list">
                    {Persona::ALL
                        .into_iter()
                        .map(|p| {
                            let (role, text, icon) = about(p);
                            view! {
                                <Row headline=words::role(role) support=text lead=Lead::Primary(icon) on_click=move |()| core.start(p)>
                                    <Icon name=IconName::Chevron />
                                </Row>
                            }
                        })
                        .collect_view()}
                </ul>
            </section>
            <section class="start-card">
                <h2 class="title-l">"Mit Einladung beitreten"</h2>
                <TextField
                    label="Einladungscode"
                    value=code
                    on_input=move |v: String| {
                        tried.set(false);
                        code.set(v.trim().to_uppercase())
                    }
                    code=true
                    max=6u32
                    placeholder="K7Q2MX"
                    on_enter=move |()| join()
                    bad=Signal::derive(move || tried.get())
                    help=Signal::derive(move || {
                        if !tried.get() {
                            "Den Code bekommst du von der Leitung deiner Gruppe.".to_string()
                        } else if !is_code(&code.get()) {
                            "Ein Code hat sechs Zeichen, Buchstaben und Ziffern.".to_string()
                        } else {
                            "Diese Vorschau ist noch mit keinem Server verbunden. Probier die App oben aus.".to_string()
                        }
                    })
                />
                <Button label="Beitreten" tone=Tone::Filled icon=IconName::Send disabled=Signal::derive(move || code.with(String::is_empty)) on_click=move |()| join() />
            </section>
        </main>
    }
}

#[cfg(test)]
mod tests {
    use super::is_code;

    #[test]
    fn a_code_has_six_unmistakable_characters() {
        assert!(is_code("K7Q2MX"));
        assert!(!is_code("K7Q2M"));
        assert!(!is_code("K7Q2M0"), "no zero: it looks like an O");
        assert!(!is_code("k7q2mx"));
    }
}
