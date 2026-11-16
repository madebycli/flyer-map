//! The Baukasten: every component of the design system on one page, alive. It is how the design is looked at and checked (in light and
//! dark, on a phone and on a wide screen) without the app around it.
use crate::ui::{theme, *};
use leptos::prelude::*;

const THEME_KEY: &str = "fm-theme";

pub fn stored_theme() -> Theme {
    let stored = window().local_storage().ok().flatten().and_then(|s| s.get_item(THEME_KEY).ok().flatten());
    let asked = window().location().search().unwrap_or_default();
    if asked.contains("dunkel") {
        Theme::Dark
    } else if asked.contains("hell") {
        Theme::Light
    } else {
        Theme::parse(&stored.unwrap_or_default())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Tap,
    Brush,
    Route,
    Lasso,
}

#[component]
fn Part(title: &'static str, children: Children) -> impl IntoView {
    view! {
        <section class="gallery-part">
            <h2 class="title-l">{title}</h2>
            <div class="gallery-box">{children()}</div>
        </section>
    }
}

#[component]
pub fn Gallery() -> impl IntoView {
    let theme_now = RwSignal::new(stored_theme());
    Effect::new(move |_| {
        let t = theme_now.get();
        theme::apply(t);
        if let Ok(Some(store)) = window().local_storage() {
            let _ = store.set_item(THEME_KEY, t.as_str());
        }
    });
    let snack = RwSignal::new(None::<Snack>);
    let say = move |text: &'static str| snack.set(Some(Snack::say(text)));
    let noop = Callback::new(|()| ());
    let mode = RwSignal::new(Mode::Tap);
    let fab_open = RwSignal::new(false);
    let liked = RwSignal::new(true);
    let houses_only = RwSignal::new(false);
    let sound = RwSignal::new(true);
    let width = RwSignal::new(40.0);
    let done = RwSignal::new(62u32);
    let sheet_open = RwSignal::new(false);
    let dialog_open = RwSignal::new(false);
    let menu_open = RwSignal::new(false);
    let name = RwSignal::new(String::from("Nordstadt"));
    let tab = RwSignal::new(0u8);
    let busy = RwSignal::new(false);
    let filter = RwSignal::new(true);

    let mode_choice =
        move |m: Mode, icon, label| FabChoice { icon, label, current: Signal::derive(move || mode.get() == m), on_pick: Callback::new(move |()| mode.set(m)) };
    let mode_icon = Signal::derive(move || match mode.get() {
        Mode::Tap => IconName::Tap,
        Mode::Brush => IconName::Brush,
        Mode::Route => IconName::Route,
        Mode::Lasso => IconName::Lasso,
    });

    view! {
        <main class="gallery">
            <header class="gallery-head">
                <div class="grow">
                    <p class="label muted">"Flyer Map 7"</p>
                    <h1 class="display">"Baukasten"</h1>
                </div>
                <Choice
                    label="Farbschema"
                    tonal=true
                    options=vec![(Theme::System, "Auto", None), (Theme::Light, "Hell", Some(IconName::Sun)), (Theme::Dark, "Dunkel", Some(IconName::Moon))]
                    value=theme_now
                    on_change=move |t| theme_now.set(t)
                />
            </header>

            <Part title="Knöpfe">
                <div class="gallery-row">
                    <Button label="Filled" tone=Tone::Filled icon=IconName::Check on_click=move |()| say("Gespeichert") />
                    <Button label="Tonal" tone=Tone::Tonal on_click=noop />
                    <Button label="Elevated" tone=Tone::Elevated on_click=noop />
                    <Button label="Outlined" tone=Tone::Outlined on_click=noop />
                    <Button label="Text" tone=Tone::Text on_click=noop />
                    <Button label="Löschen" tone=Tone::Danger icon=IconName::Trash on_click=noop />
                    <Button label="Gesperrt" tone=Tone::Filled disabled=true on_click=noop />
                </div>
                <div class="gallery-row">
                    <Button label="XS" size=Size::Xs tone=Tone::Tonal on_click=noop />
                    <Button label="Klein" tone=Tone::Tonal on_click=noop />
                    <Button label="Mittel" size=Size::M tone=Tone::Filled icon=IconName::Plus on_click=noop />
                    <Button label="Eckig" size=Size::M tone=Tone::Tonal square=true on_click=noop />
                    <Button
                        label="Hochladen"
                        size=Size::M
                        tone=Tone::Filled
                        icon=IconName::Upload
                        busy=busy
                        on_click=move |()| {
                            busy.set(true);
                            set_timeout(move || busy.set(false), std::time::Duration::from_millis(2600));
                        }
                    />
                </div>
                <div class="gallery-row">
                    <Button label="Lauf starten" size=Size::L tone=Tone::Filled icon=IconName::Flag on_click=noop />
                </div>
                <div class="gallery-row">
                    <IconButton icon=IconName::Settings label="Einstellungen" on_click=noop />
                    <IconButton icon=IconName::Locate label="Mein Standort" tone=Tone::Tonal on_click=noop />
                    <IconButton icon=IconName::Layers label="Karte" tone=Tone::Filled width=Width::Wide on_click=noop />
                    <IconButton icon=IconName::Undo label="Zurücknehmen" tone=Tone::Outlined width=Width::Narrow on_click=noop />
                    <IconButton icon=IconName::Message label="Notizen" tone=Tone::Tonal badge=Signal::stored(3u32) on_click=noop />
                    <IconButton icon=IconName::Flag label="Merken" tone=Tone::Tonal size=Size::M pressed=liked on_click=move |()| liked.update(|l| *l = !*l) />
                </div>
            </Part>

            <Part title="Knopfgruppen">
                <ButtonGroup label="Status">
                    <Button label="Erledigt" size=Size::M tone=Tone::Done icon=IconName::Check on_click=noop />
                    <Button label="Später" size=Size::M tone=Tone::Later icon=IconName::Later on_click=noop />
                    <Button label="Geht nicht" size=Size::M tone=Tone::Nope icon=IconName::Blocked on_click=noop />
                </ButtonGroup>
                <Choice
                    label="Werkzeug"
                    options=vec![
                        (Mode::Tap, "Stempeln", Some(IconName::Tap)),
                        (Mode::Brush, "Wischen", Some(IconName::Brush)),
                        (Mode::Route, "Strecke", Some(IconName::Route)),
                        (Mode::Lasso, "Lasso", Some(IconName::Lasso)),
                    ]
                    value=mode
                    on_change=move |m| mode.set(m)
                />
            </Part>

            <Part title="FAB, FAB-Menü und Werkzeugleiste">
                <div class="gallery-row end">
                    <Fab icon=IconName::Plus label="Neues Gebiet" on_click=noop />
                    <Fab icon=IconName::Pen label="Zeichnen" tone=FabTone::Tertiary extended=true on_click=noop />
                    <Fab icon=IconName::Check label="Erledigt" size=FabSize::M tone=FabTone::Done on_click=noop />
                    <Fab icon=IconName::Flag label="Lauf starten" size=FabSize::L tone=FabTone::Primary on_click=noop />
                </div>
                <div class="gallery-row end tall">
                    <Toolbar label="Schnellleiste">
                        <IconButton icon=IconName::Hand label="Hand" pressed=liked on_click=move |()| liked.update(|l| *l = !*l) />
                        <IconButton icon=IconName::Layers label="Karte" on_click=noop />
                        <IconButton icon=IconName::House label="Nur Häuser" pressed=houses_only on_click=move |()| houses_only.update(|h| *h = !*h) />
                        <ToolbarSep />
                        <IconButton icon=IconName::Undo label="Zurücknehmen" tone=Tone::Filled on_click=noop />
                    </Toolbar>
                    <Toolbar label="Zeichnen" vibrant=true>
                        <IconButton icon=IconName::Polygon label="Punkte" pressed=Signal::stored(true) on_click=noop />
                        <IconButton icon=IconName::Brush label="Freihand" on_click=noop />
                        <IconButton icon=IconName::Cut label="Teilen" on_click=noop />
                    </Toolbar>
                    <span class="grow"></span>
                    <FabMenu
                        icon=mode_icon
                        label="Werkzeug"
                        open=fab_open
                        size=FabSize::M
                        choices=vec![
                            mode_choice(Mode::Tap, IconName::Tap, "Stempeln"),
                            mode_choice(Mode::Brush, IconName::Brush, "Wischen"),
                            mode_choice(Mode::Route, IconName::Route, "Strecke"),
                            mode_choice(Mode::Lasso, IconName::Lasso, "Lasso"),
                        ]
                    />
                </div>
            </Part>

            <Part title="Listen, Karten und Chips">
                <div class="chips">
                    <Chip label="Alle" selected=filter on_click=move |()| filter.update(|f| *f = !*f) />
                    <Chip label="Offen" icon=IconName::Open on_click=noop />
                    <Chip label="Gruppe Nord" icon=IconName::Users />
                    <Chip label="212 Häuser" icon=IconName::House />
                </div>
                <List heading="Gebiete">
                    <Row headline="Nordstadt" support="Gruppe Nord · 212 Häuser" lead=Lead::Primary(IconName::MapPin) selected=true on_click=noop>
                        <Ring value=done meter=Meter::Done />
                    </Row>
                    <Row headline="Am Hang" support="Gruppe Nord · 88 Häuser" lead=Lead::Icon(IconName::MapPin) on_click=noop>
                        <Ring value=Signal::stored(12u32) meter=Meter::Done />
                    </Row>
                    <Row headline="Altstadt" support="noch niemand unterwegs" lead=Lead::Tertiary(IconName::Warning) on_click=noop>
                        <Icon name=IconName::Chevron />
                    </Row>
                </List>
                <ul class="list">
                    <Switch label="Ton" support="Ein kurzer Klang bei jedem Haus" on=sound on_change=move |v| sound.set(v) />
                    <Switch label="Nur Häuser" on=houses_only on_change=move |v| houses_only.set(v) />
                </ul>
                <div class="gallery-cards">
                    <div class="card hero primary">
                        <p class="label">"Lauf · seit 14:05"</p>
                        <p class="headline-l">"Nordstadt"</p>
                        <p class="body">"3 Personen · 131 von 212 Häusern"</p>
                    </div>
                    <div class="card outlined stack">
                        <div class="row">
                            <Avatar name="Anna Schmidt" />
                            <div class="grow">
                                <p class="title">"Anna Schmidt"</p>
                                <p class="body muted">"Leitung · Gruppe Nord"</p>
                            </div>
                            <span class="badge primary">"2"</span>
                        </div>
                    </div>
                </div>
            </Part>

            <Part title="Felder">
                <TextField label="Name des Gebiets" value=name on_input=move |v| name.set(v) icon=IconName::Pen help="Bis zu 60 Zeichen" max=60u32 />
                <TextField label="Einladungscode" value=Signal::stored(String::from("K7Q2MX")) on_input=move |_| () code=true />
                <TextField label="Notiz" value=Signal::stored(String::new()) on_input=move |_| () area=true placeholder="Hund im Hof, Briefkasten hinten" bad=true help="Der Server hat die Notiz abgelehnt" />
                <label class="searchbar">
                    <Icon name=IconName::Search />
                    <input type="search" placeholder="Straße, Gebiet, Person oder Befehl" />
                    <IconButton icon=IconName::Menu label="Menü" on_click=noop />
                </label>
                <Slider label="Breite des Pinsels" value=width on_change=move |v| width.set(v) />
                <Tabs
                    label="Studio"
                    options=vec![(0u8, "Gebiete", Some(IconName::MapPin)), (1u8, "Läufe", Some(IconName::Flag)), (2u8, "Personen", Some(IconName::Users)), (3u8, "Zugänge", Some(IconName::Shield))]
                    value=tab
                    on_change=move |t| tab.set(t)
                />
            </Part>

            <Part title="Rückmeldung">
                <Progress value=done label="Fortschritt" meter=Meter::Done thick=true />
                <Progress value=Signal::stored(28u32) label="Hochladen" />
                <Slider label="Fortschritt einstellen" value=Signal::derive(move || f64::from(done.get())) on_change=move |v| done.set(v as u32) />
                <div class="gallery-row">
                    <Loading size=LoadingSize::Small />
                    <Loading />
                    <Loading contained=true />
                    <Loading size=LoadingSize::Large />
                    <Ring value=done />
                </div>
                <Banner icon=IconName::CloudOff text="Offline. 14 Änderungen warten auf dem Gerät.">
                    <Button label="Erneut" tone=Tone::Text on_click=noop />
                </Banner>
                <Banner icon=IconName::Warning text="Das Tageslimit des Servers ist erreicht. Du kannst weiterarbeiten." kind=BannerKind::Error />
                <Banner icon=IconName::Info text="Nur ansehen: du hast hier kein Schreibrecht." kind=BannerKind::Quiet />
                <Empty icon=IconName::MapPin title="Noch kein Gebiet" text="Zeichne das erste Gebiet auf der Karte. Häuser und Straßen kommen von selbst dazu.">
                    <Button label="Gebiet zeichnen" tone=Tone::Filled icon=IconName::Pen on_click=noop />
                </Empty>
            </Part>

            <Part title="Blatt, Dialog, Menü, Snackbar">
                <div class="gallery-row">
                    <Button label="Blatt öffnen" tone=Tone::Tonal on_click=move |()| sheet_open.set(true) />
                    <Button label="Dialog" tone=Tone::Tonal on_click=move |()| dialog_open.set(true) />
                    <span class="menu-host">
                        <Button label="Menü" tone=Tone::Tonal icon=IconName::More on_click=move |()| menu_open.set(true) />
                        <Menu
                            open=menu_open
                            origin="top left"
                            items=vec![
                                MenuItem::new(IconName::Pen, "Umbenennen", noop),
                                MenuItem::new(IconName::Swap, "Übergeben", noop),
                                MenuItem::new(IconName::Trash, "Löschen", noop).danger(),
                            ]
                        />
                    </span>
                    <Button
                        label="Snackbar"
                        tone=Tone::Tonal
                        on_click=move |()| snack.set(Some(Snack { text: "12 Häuser als erledigt markiert".into(), action: Some(("Zurück", Callback::new(move |()| say("Zurückgenommen")))) }))
                    />
                </div>
            </Part>
        </main>

        <Scrim open=sheet_open on_close=move |()| sheet_open.set(false) />
        <Sheet
            open=sheet_open
            title="Nordstadt"
            side=true
            on_close=move |()| sheet_open.set(false)
            foot=move || {
                view! {
                    <Button label="Lauf starten" size=Size::M tone=Tone::Filled icon=IconName::Flag on_click=move |()| sheet_open.set(false) />
                    <Button label="Übergeben" size=Size::M tone=Tone::Tonal on_click=noop />
                }
            }
        >
            <Progress value=done label="Fortschritt" meter=Meter::Done thick=true />
            <div class="chips">
                <Chip label="131 erledigt" icon=IconName::Check />
                <Chip label="9 später" icon=IconName::Later />
                <Chip label="2 gehen nicht" icon=IconName::Blocked />
            </div>
            <List heading="Unterwegs">
                <Row headline="Anna Schmidt" support="seit 14:05" lead=Lead::Icon(IconName::Users) />
                <Row headline="Ben" support="seit 14:20" lead=Lead::Icon(IconName::Users) />
            </List>
        </Sheet>
        <Dialog open=dialog_open title="Gebiet löschen?" text="Die 131 Markierungen in „Nordstadt“ gehen für alle verloren." on_close=move |()| dialog_open.set(false)>
            <Button label="Abbrechen" tone=Tone::Text on_click=move |()| dialog_open.set(false) />
            <Button label="Löschen" tone=Tone::Danger on_click=move |()| dialog_open.set(false) />
        </Dialog>
        <Snackbar snack=snack />
    }
}
