//! Settings and help: few things, each said plainly.
use crate::{app::state::Ui, core::Core, model::words, ui::*};
use leptos::prelude::*;

#[component]
pub fn Settings(core: Core, ui: Ui) -> impl IntoView {
    // what this device keeps, not a fresh default each time the page opens
    let vibrate = RwSignal::new(crate::platform::vibrate_on());
    let sound = RwSignal::new(crate::platform::sound_on());
    let vibrates = crate::platform::vibrates();
    let who =
        Memo::new(move |_| core.read(|i| (i.device.me().principal.clone(), i.device.me().access.grants.iter().map(|g| g.role).min())).unwrap_or_default());
    let live = Memo::new(move |_| core.read(|i| (i.device.is_live(), i.device.waiting())).unwrap_or((false, 0)));
    view! {
        <div class="stack">
            <div class="card stack">
                <div class="row">
                    <Avatar name=Signal::derive(move || who.get().0) />
                    <div class="grow">
                        <p class="title">{move || who.get().0}</p>
                        <p class="body muted">{move || {
                            let place = core.peek_remote(|r| r.name.clone()).unwrap_or_else(|| "Probe-Aktion auf diesem Gerät".into());
                            format!("{} · {place}", who.get().1.map(words::role).unwrap_or("Gast"))
                        }}</p>
                    </div>
                </div>
                <p class="body muted">{move || match live.get() {
                    (true, 0) => "Verbunden. Alles ist gespeichert.".to_string(),
                    (true, n) => format!("Verbunden. {n} Änderungen gehen mit dem nächsten Takt raus."),
                    (false, n) => format!("Nicht verbunden. {n} Änderungen warten auf dem Gerät."),
                }}</p>
                <Button
                    label=Signal::derive(move || if core.is_remote() { "Andere Aktion wählen".to_string() } else { "Andere Rolle ausprobieren".to_string() })
                    tone=Tone::Tonal
                    icon=IconName::Swap
                    on_click=move |()| crate::screens::topbar::run_cmd(core, ui, crate::model::search::Cmd::Leave)
                />
            </div>
            <Show when=move || core.is_remote() && crate::core::passkey::available()>
                <Button
                    label="Passkey für dieses Gerät anlegen"
                    tone=Tone::Tonal
                    icon=IconName::Lock
                    on_click=move |()| {
                        leptos::task::spawn_local(async move {
                            match crate::core::passkey::add().await {
                                Ok(()) => ui.note("Passkey angelegt. Ab jetzt geht die Anmeldung ohne Passwort."),
                                Err(e) => ui.say(e),
                            }
                        })
                    }
                />
            </Show>
            <h3 class="title-s">"Design"</h3>
            <Choice label="Design" tonal=true options=vec![(Theme::System, "Wie Gerät", None), (Theme::Light, "Hell", Some(IconName::Sun)), (Theme::Dark, "Dunkel", Some(IconName::Moon))] value=ui.theme on_change=move |t| ui.theme.set(t) />
            <ul class="list">
                <Switch
                    label="Linke Hand"
                    support="Die Leiste beim Markieren liegt links unter dem Daumen"
                    on=ui.left_hand
                    on_change=move |v: bool| {
                        ui.left_hand.set(v);
                        crate::platform::keep("fm-hand", if v { "left" } else { "right" });
                    }
                />
                {vibrates
                    .then(|| {
                        view! {
                            <Switch
                                label="Vibration"
                                support="Ein kurzes Zeichen bei jedem gesetzten Haus"
                                on=vibrate
                                on_change=move |v: bool| {
                                    vibrate.set(v);
                                    crate::platform::set_vibrate(v);
                                }
                            />
                        }
                    })}
                <Switch
                    label="Ton"
                    support=if vibrates { "Ein leiser Ton bei jedem gesetzten Haus" } else { "Ein leiser Ton bei jedem gesetzten Haus (dieses Gerät kann nicht vibrieren)" }
                    on=sound
                    on_change=move |v: bool| {
                        sound.set(v);
                        crate::platform::set_sound(v);
                    }
                />
            </ul>
            <Button label="Hilfe" tone=Tone::Text icon=IconName::Help on_click=move |()| ui.show(crate::app::state::Place::Help) />
            <p class="body-s muted">{format!("Flyer Map 8 · Protokoll {}", fm_protocol::VERSION)}</p>
        </div>
    }
}

#[component]
pub fn Help() -> impl IntoView {
    let topics: [(IconName, &str, &str); 10] = [
        (IconName::Search, "Suchleiste", "Antippen zeigt Gebiete, Läufe, Team und Einladen. Tippen sucht Straßen, Häuser, Gebiete, Personen und Befehle."),
        (
            IconName::Tap,
            "Markieren",
            "Der Knopf unten rechts: Gebiet wählen, dann mit dem laufenden Lauf mitmachen, einen Lauf starten oder ohne Lauf markieren. „Fertig“ beendet es.",
        ),
        (IconName::MapPin, "Gebiet antippen", "Zeigt, wie weit es ist und wer unterwegs ist. „Hier verteilen“ geht auch von dort."),
        (
            IconName::Tap,
            "Tippen",
            "Ein Haus antippen setzt es auf den gewählten Status. Nochmal antippen nimmt es zurück. Eine Straße antippen setzt alle ihre Häuser.",
        ),
        (IconName::Brush, "Wischen", "Mit einem Finger über eine Häuserreihe wischen. Mit zwei Fingern bewegst du die Karte."),
        (IconName::Route, "Strecke", "Erstes und letztes Haus einer Straße antippen: alles dazwischen wird gesetzt."),
        (IconName::Lasso, "Lasso", "Eine Schlinge um Häuser ziehen: alles darin wird gesetzt."),
        (
            IconName::Check,
            "Status und Werkzeug",
            "Unten antippen klappt die Auswahl auf. Schneller: draufdrücken, auf die Wahl ziehen, loslassen. Tasten: 1 2 3 4 und T W S L A.",
        ),
        (IconName::Fit, "Mehr Karte", "Ein Tipp auf eine leere Stelle der Karte blendet Leiste und Knöpfe aus, der nächste holt sie zurück."),
        (IconName::CloudOff, "Ohne Netz", "Alles geht auch ohne Verbindung. Änderungen warten auf dem Gerät und gehen raus, sobald es wieder Netz gibt."),
    ];
    view! {
        <ul class="list full">
            {topics.into_iter().map(|(icon, title, text)| view! { <Row headline=title support=text lead=Lead::Primary(icon) /> }).collect_view()}
        </ul>
        <p class="body muted">"Was du darfst, entscheidet der Server. Was du nicht darfst, bietet die App gar nicht erst an."</p>
    }
}
