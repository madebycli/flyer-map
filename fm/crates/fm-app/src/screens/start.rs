//! The first screen. With a server: sign in, or join with an invitation, then choose the Aktion. Without one (the app opened from files),
//! or to look first: try it out as one of four roles on a made-up Aktion on this device.
use crate::{
    core::{
        directory::{self, AktionRow, Me},
        Core,
    },
    model::words,
    ui::*,
};
use fm_local::Persona;
use fm_protocol::is_code;
use fm_rights::Role;
use leptos::{prelude::*, task::spawn_local};

fn about(p: Persona) -> (Role, &'static str, IconName) {
    match p {
        Persona::Admin => (Role::Admin, "Gebiete zeichnen, Gruppen und Einladungen verwalten, alles sehen", IconName::Shield),
        Persona::Lead => (Role::Lead, "Die Gruppe Nord führen: Gebiete, Läufe, Leute einladen", IconName::Flag),
        Persona::Member => (Role::Member, "In den Gebieten der Gruppe Nord verteilen und markieren", IconName::Tap),
        Persona::Viewer => (Role::Viewer, "Zusehen, wie weit alles ist, ohne etwas zu ändern", IconName::Eye),
        Persona::Helper => (Role::Helper, "Teile eines Sammelbezirks übernehmen und abholen", IconName::Hand),
    }
}

/// What is known about the server.
#[derive(Clone, PartialEq)]
enum Found {
    Looking,
    /// No server answers here: only the try-out.
    Alone,
    SignedOut,
    SignedIn(Me, Vec<AktionRow>),
}

/// Ask the directory who this is and what they may enter. The answer comes after a while; the start screen may be gone by then (the
/// person went into the try-out), so nothing here may count on it: every write after an `await` is a `try_`.
fn look(found: RwSignal<Found>) {
    spawn_local(async move {
        found.try_set(match directory::me().await {
            Err(()) => Found::Alone,
            Ok(None) => Found::SignedOut,
            Ok(Some(me)) => {
                let list = directory::aktionen().await;
                Found::SignedIn(me, list)
            }
        });
    });
}

#[component]
pub fn Start(core: Core) -> impl IntoView {
    let found = RwSignal::new(Found::Looking);
    // a link with an invitation (`…#code=…`, from "Link teilen" of a Lauf or an invitation): the code is filled in, joining comes first
    let linked = crate::platform::linked_code();
    let (l1, l2) = (linked.clone(), linked.clone());
    look(found);
    view! {
        <main class="start">
            <section class="start-hero">
                <span class="start-mark" aria-hidden="true"><Icon name=IconName::MapPin /></span>
                <h1 class="display">"Flyer Map"</h1>
                <p class="body-l muted">"Die Karte für das Verteilen von Tür zu Tür: wer wo war, was noch fehlt, und wer gerade unterwegs ist."</p>
            </section>
            {move || match found.get() {
                Found::Looking => view! { <div class="start-card row"><Loading size=LoadingSize::Small /><span class="body muted">"Einen Moment …"</span></div> }.into_any(),
                Found::SignedIn(me, list) => view! {
                    {l1.clone().map(|c| view! { <Join found=found code=c /> })}
                    <Aktionen core=core me=me list=list found=found />
                }
                .into_any(),
                Found::SignedOut => match l2.clone() {
                    Some(c) => view! { <Join found=found code=c /> <SignIn found=found /> }.into_any(),
                    None => view! { <SignIn found=found /> <Join found=found /> }.into_any(),
                },
                Found::Alone => match directory::last() {
                    // no answer, but this device was in an Aktion: go on there; the edits wait on the device
                    Some((aktion, me)) => {
                        let name = aktion.name.clone();
                        view! {
                            <section class="start-card">
                                <h2 class="title-l">"Ohne Netz"</h2>
                                <p class="body muted">"Der Server ist gerade nicht erreichbar. Du kannst weiterarbeiten; deine Änderungen warten auf dem Gerät und gehen raus, sobald es wieder Netz gibt."</p>
                                <Button label=format!("Weiter in {name}") tone=Tone::Filled icon=IconName::CloudOff on_click=move |()| core.join(aktion.clone(), me.clone()) />
                            </section>
                        }
                        .into_any()
                    }
                    None => view! { <p class="banner quiet">"Diese Ausgabe ist mit keinem Server verbunden. Du kannst die App hier ausprobieren."</p> }.into_any(),
                },
            }}
            <Try core=core />
        </main>
    }
}

#[component]
fn Aktionen(core: Core, me: Me, list: Vec<AktionRow>, found: RwSignal<Found>) -> impl IntoView {
    let empty = list.is_empty();
    let name = me.name.clone();
    // signing out takes what this person kept off the device (it may be shared)
    let person = StoredValue::new(me.id.clone());
    let waiting = RwSignal::new(0usize);
    // the Organisations in which this person may make Aktionen (owner, admin; P3): a new one goes into the first
    let mut orgs: Vec<String> = me.access.grants.iter().map(|g| g.scope.org().0.clone()).collect();
    orgs.sort();
    orgs.dedup();
    orgs.retain(|o| directory::may_manage(&me.access, o, None));
    let org_for_new = StoredValue::new(orgs.first().cloned().unwrap_or_default());
    let (creating, new_name, failed) = (RwSignal::new(false), RwSignal::new(String::new()), RwSignal::new(None::<String>));
    let leave = move || {
        spawn_local(async move {
            directory::forget();
            crate::core::store::forget(&person.get_value()).await;
            directory::sign_out().await;
            look(found);
        })
    };
    view! {
        <section class="start-card">
            <div class="row">
                <Avatar name=name.clone() />
                <div class="grow">
                    <h2 class="title-l">{format!("Hallo {name}")}</h2>
                    <p class="body muted">"Wähle die Aktion, in der du heute unterwegs bist."</p>
                </div>
            </div>
            {empty.then(|| view! { <p class="body muted">"Du gehörst noch zu keiner Aktion. Lass dir von der Leitung eine Einladung geben."</p> })}
            <ul class="list">
                {list
                    .into_iter()
                    .map(|row| {
                        let (r, m) = (row.clone(), me.clone());
                        view! {
                            <Row headline=row.name.clone() support="Aktion" lead=Lead::Primary(IconName::Flag) on_click=move |()| core.join(r.clone(), m.clone())>
                                <Icon name=IconName::Chevron />
                            </Row>
                        }
                    })
                    .collect_view()}
            </ul>
            {move || failed.get().map(|e| view! { <Banner icon=IconName::Warning text=e kind=BannerKind::Quiet /> })}
            {(!orgs.is_empty()).then(|| view! {
                <ul class="list" aria-label="Neu">
                    <Row headline="Neue Aktion" lead=Lead::Icon(IconName::Plus) on_click=move |()| {
                        new_name.set(String::new());
                        creating.set(true);
                    } />
                </ul>
            })}
            <Dialog
                open=creating
                title="Neue Aktion"
                on_close=move |()| creating.set(false)
                body=move || view! { <TextField label="Name" value=new_name on_input=move |v| new_name.set(v) max=80u32 /> }
            >
                <Button label="Abbrechen" tone=Tone::Text on_click=move |()| creating.set(false) />
                <Button label="Anlegen" tone=Tone::Filled disabled=Signal::derive(move || new_name.with(|n| n.trim().is_empty())) on_click=move |()| {
                    let (org, name) = (org_for_new.get_value(), new_name.get_untracked().trim().to_string());
                    creating.set(false);
                    spawn_local(async move {
                        match directory::create_aktion(&org, &name).await {
                            Ok(_) => look(found),
                            Err(e) => {
                                failed.set(Some(e));
                            }
                        }
                    });
                } />
            </Dialog>
            <Button
                label="Abmelden"
                tone=Tone::Text
                icon=IconName::Exit
                on_click=move |()| {
                    // edits that are not at the server yet would go with what is taken off the device: ask first
                    let n = crate::core::store::unsent(&person.get_value());
                    if n > 0 {
                        waiting.set(n);
                    } else {
                        leave()
                    }
                }
            />
            <Dialog
                open=Signal::derive(move || waiting.get() > 0)
                title="Noch nicht gesendet"
                text=Signal::derive(move || {
                    let n = waiting.get();
                    let what = if n == 1 { "Eine Änderung ist".to_string() } else { format!("{n} Änderungen sind") };
                    format!("{what} noch nicht beim Server. Beim Abmelden wird alles von diesem Gerät gelöscht, auch sie. Öffne die Aktion mit Netz, dann gehen sie raus.")
                })
                on_close=move |()| waiting.set(0)
            >
                <Button label="Abbrechen" tone=Tone::Text on_click=move |()| waiting.set(0) />
                <Button label="Trotzdem abmelden" tone=Tone::Text on_click=move |()| { waiting.set(0); leave() } />
            </Dialog>
        </section>
    }
}

#[component]
fn SignIn(found: RwSignal<Found>) -> impl IntoView {
    let (handle, password, error, busy) = (RwSignal::new(String::new()), RwSignal::new(String::new()), RwSignal::new(None::<String>), RwSignal::new(false));
    let go = move || {
        busy.set(true);
        spawn_local(async move {
            match directory::sign_in(&handle.get_untracked(), &password.get_untracked()).await {
                Ok(()) => look(found),
                Err(e) => {
                    error.try_set(Some(e));
                }
            }
            busy.try_set(false);
        });
    };
    view! {
        <section class="start-card">
            <h2 class="title-l">"Anmelden"</h2>
            <TextField label="Name" value=handle on_input=move |v| handle.set(v) icon=IconName::Users autofocus=true />
            <TextField label="Passwort" value=password on_input=move |v| password.set(v) kind="password" on_enter=move |()| go() bad=Signal::derive(move || error.with(Option::is_some)) help=Signal::derive(move || error.get().unwrap_or_default()) />
            <Button label="Anmelden" tone=Tone::Filled busy=busy disabled=Signal::derive(move || handle.with(String::is_empty) || password.with(String::is_empty)) on_click=move |()| go() />
            {crate::core::passkey::available().then(|| view! {
                <Button
                    label="Mit Passkey anmelden"
                    tone=Tone::Tonal
                    icon=IconName::Lock
                    on_click=move |()| {
                        spawn_local(async move {
                            match crate::core::passkey::sign_in().await {
                                Ok(()) => look(found),
                                Err(e) => {
                                    error.try_set(Some(e));
                                }
                            }
                        })
                    }
                />
            })}
        </section>
    }
}

#[component]
fn Join(found: RwSignal<Found>, #[prop(optional, into)] code: String) -> impl IntoView {
    let (code, name, error, busy) = (RwSignal::new(code.to_uppercase()), RwSignal::new(String::new()), RwSignal::new(None::<String>), RwSignal::new(false));
    let valid = Signal::derive(move || is_code(&code.get()));
    let go = move || {
        if !valid.get_untracked() {
            return error.set(Some("Ein Code hat zehn Zeichen, zum Beispiel ABCDE-FGHJK.".into()));
        }
        busy.set(true);
        spawn_local(async move {
            match directory::redeem(&code.get_untracked(), name.get_untracked().trim()).await {
                Ok(()) => look(found),
                Err(e) => {
                    error.try_set(Some(e));
                }
            }
            busy.try_set(false);
        });
    };
    view! {
        <section class="start-card">
            <h2 class="title-l">"Mit Einladung beitreten"</h2>
            <TextField
                label="Einladungscode"
                value=code
                on_input=move |v: String| {
                    error.set(None);
                    code.set(v.trim().to_uppercase())
                }
                code=true
                max=11u32
                placeholder="ABCDE-FGHJK"
                bad=Signal::derive(move || error.with(Option::is_some))
                help=Signal::derive(move || error.get().unwrap_or_else(|| "Den Code bekommst du von der Leitung deiner Gruppe.".into()))
            />
            <Show when=move || valid.get()>
                <TextField label="Dein Name" value=name on_input=move |v| name.set(v) icon=IconName::Users max=60u32 on_enter=move |()| go() help="So sehen dich die anderen." />
            </Show>
            <Button label="Beitreten" tone=Tone::Filled icon=IconName::Send busy=busy disabled=Signal::derive(move || !valid.get() || name.with(|n| n.trim().is_empty())) on_click=move |()| go() />
        </section>
    }
}

#[component]
fn Try(core: Core) -> impl IntoView {
    view! {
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
    }
}

#[cfg(test)]
mod tests {
    use fm_protocol::is_code;

    #[test]
    fn a_code_is_the_directorys() {
        assert!(is_code("ABCDE-FGHJK"));
        assert!(is_code("abcdefghjk"));
        assert!(!is_code("ABCDE"));
    }
}
