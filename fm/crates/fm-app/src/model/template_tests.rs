use super::*;
use fm_domain::{Gebiet, Gruppe, Held};

fn square(x: f64) -> Vec<[f64; 2]> {
    vec![[x, 0.0], [x + 0.001, 0.0], [x + 0.001, 0.001], [x, 0.001], [x, 0.0]]
}

fn world() -> World {
    let mut w = World::default();
    for (id, name, color) in [("g1", "Nord", 0u8), ("g2", "Süd", 3)] {
        w.gruppen.insert(GruppeId::new(id), Held { value: Gruppe { id: GruppeId::new(id), name: name.into(), color, rev: 1 }, deleted: false });
    }
    let gebiet = |id: &str, name: &str, art: Art, gruppe: Option<&str>, parent: Option<&str>, x: f64| Gebiet {
        id: GebietId::new(id),
        art,
        gruppe: gruppe.map(GruppeId::new),
        parent: parent.map(GebietId::new),
        name: name.into(),
        ring: square(x),
        rev: 4,
        collected: None,
        map: None,
    };
    for g in [
        gebiet("a1", "Altstadt", Art::Austeilen, Some("g1"), None, 0.0),
        gebiet("a2", "Am Hang", Art::Austeilen, None, None, 0.01),
        gebiet("h1", "Sammelbezirk", Art::Abholen, None, None, 0.02),
        gebiet("h2", "Ost 1", Art::Abholen, None, Some("h1"), 0.02),
    ] {
        w.gebiete.insert(g.id.clone(), Held { value: g, deleted: false });
    }
    w
}

fn hex(i: u8) -> String {
    format!("#00000{i}")
}

#[test]
fn a_template_holds_the_gruppen_and_the_gebiete_to_distribute_in_and_reads_back() {
    let t = make(" Frühjahr ", &world(), hex);
    assert_eq!(t.name, "Frühjahr");
    assert_eq!(t.teams, [Team { name: "Nord".into(), color: "#000000".into() }, Team { name: "Süd".into(), color: "#000003".into() }]);
    let names: Vec<_> = t.areas.iter().map(|a| (a.name.as_str(), a.team.as_str())).collect();
    assert_eq!(names, [("Altstadt", "Nord"), ("Am Hang", "")], "collecting areas are not part of it");
    let back = parse(&to_text(&t)).expect("its own file reads back");
    assert_eq!(back, t);
    assert!(plan(&back, &world()).is_empty(), "the same file again plans nothing");
    assert_eq!(file_name("Frühjahr 2027/Nord"), "fruhjahr-2027-nord.aktion.json");
    assert_eq!(file_name("///"), "aktion.aktion.json");
}

#[test]
fn a_file_from_elsewhere_is_checked_before_anything_is_taken() {
    let ok = r##"{"format":"verteil-flyer-action-template","version":1,"name":"V5","teams":[{"name":"Nord","color":"#4F7CFF"}],
        "areas":[{"name":"Altstadt","team":"Nord","ring":[[0,0],[0.001,0],[0.001,0.001],[0,0]]}],"rules":{"housesOnly":true},"extra":1}"##;
    let t = parse(ok).expect("a v5 file");
    assert_eq!((t.teams[0].color.as_str(), t.rules.houses_only, t.areas[0].ring.len()), ("#4f7cff", true, 4));
    let with = |from: &str, to: &str| ok.replacen(from, to, 1);
    let no = |text: &str| parse(text).expect_err("refused");
    assert_eq!(no("{"), "Das ist keine gültige Vorlagen-Datei.");
    assert_eq!(no(&with("verteil-flyer", "x")), "Das ist keine Vorlage für eine Aktion.");
    assert_eq!(no(&with(r#""version":1"#, r#""version":2"#)), "Diese Vorlage stammt aus einer anderen Version.");
    assert_eq!(no(&with("#4F7CFF", "blue")), "Eine Gruppe der Vorlage ist unvollständig.");
    assert_eq!(no(&with(r#""team":"Nord""#, r#""team":"West""#)), "Das Gebiet „Altstadt“ nennt eine Gruppe, die es in der Vorlage nicht gibt.");
    assert_eq!(no(&with("[0.001,0.001],", "[0.001,0.001],[200,0],")), "Der Umriss von „Altstadt“ ist ungültig.");
    assert_eq!(no(&with("[[0,0],[0.001,0],[0.001,0.001],[0,0]]", "[[0,0],[1,1]]")), "Der Umriss von „Altstadt“ ist ungültig.");
    assert_eq!(
        no(&with(r#"[{"name":"Altstadt""#, r#"[{"name":"altstadt","team":"","ring":[[0,0],[1,0],[1,1]]},{"name":"Altstadt""#)),
        "Das Gebiet „Altstadt“ kommt doppelt vor."
    );
    assert_eq!(no(&with(r#""areas":[{"#, r#""areas":[],"x":[{"#)), "Die Vorlage braucht 1 bis 300 Gebiete.");
    assert_eq!(no(&" ".repeat(600 * 1024)), "Die Datei ist zu groß für eine Vorlage.");
}

#[test]
fn the_plan_goes_by_names_and_never_deletes() {
    let mut t = make("x", &world(), hex);
    t.teams.push(Team { name: "West".into(), color: "#ffffff".into() });
    t.areas[0].ring = square(0.5); // Altstadt gets a new outline
    t.areas.remove(1); // Am Hang is not in the template: it stays
    t.areas.push(Area { name: "Neuland".into(), team: "West".into(), ring: square(0.7) });
    t.areas.push(Area { name: "sammelbezirk".into(), team: String::new(), ring: square(0.9) });
    let p = plan(&t, &world());
    assert_eq!(p.new_gruppen.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["West"]);
    assert_eq!(p.new_gebiete.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Neuland", "sammelbezirk"], "a collecting area is not the same");
    assert_eq!(p.reshaped, [(GebietId::new("a1"), square(0.5), 4)]);
    assert_eq!((p.same, p.kept), (0, 1));
}

#[test]
fn a_colour_from_elsewhere_becomes_the_nearest_of_the_palette() {
    let palette = ["#ff0000", "#00ff00", "#0000ff"];
    assert_eq!(nearest("#f01010", &palette), 0);
    assert_eq!(nearest("#1010e0", &palette), 2);
    assert_eq!(nearest("nonsense", &palette), 0);
}

#[test]
fn names_that_repeat_get_a_number() {
    let mut w = world();
    let mut twin = w.gebiete[&GebietId::new("a1")].clone();
    twin.value.id = GebietId::new("a9");
    w.gebiete.insert(GebietId::new("a9"), twin);
    let t = make("x", &w, hex);
    assert_eq!(t.areas.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Altstadt", "Altstadt 2", "Am Hang"]);
    assert!(parse(&to_text(&t)).is_ok(), "and the file reads back");
}
