//! Vorlagen (Plan 064 P11, as v5): the whole map of an Aktion as one small file, for the next campaign: its Gruppen (name, colour) and its
//! Gebiete (name, Gruppe, outline). No progress, no notes, no people: the houses are found again from the outlines. The file is v5's format,
//! so a template from v5 loads here. Loading shows a plan first; names decide what is "the same"; nothing is deleted or moved between
//! Gruppen; the same file again plans nothing. Collecting areas (Abholen) are not part of a template. Pure, tested without a browser.
use super::search::fold;
use fm_domain::{Art, GebietId, GruppeId, World};
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;

pub const FORMAT: &str = "verteil-flyer-action-template";
pub const VERSION: u64 = 1;
const MAX_BYTES: usize = 512 * 1024;
const MAX_TEAMS: usize = 40;
const MAX_AREAS: usize = 300;
const MAX_POINTS: usize = 2_000;
const NAME_MAX: usize = 80;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Team {
    pub name: String,
    /// `#rrggbb`.
    pub color: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Area {
    pub name: String,
    /// The name of one of the template's teams; empty for a Gebiet without a Gruppe.
    pub team: String,
    /// Closed, `[lng, lat]`.
    pub ring: Vec<[f64; 2]>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Rules {
    #[serde(rename = "housesOnly")]
    pub houses_only: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Template {
    pub format: &'static str,
    pub version: u64,
    pub name: String,
    pub teams: Vec<Team>,
    pub areas: Vec<Area>,
    pub rules: Rules,
}

fn clean(text: &str, fallback: &str) -> String {
    let t: String = text.trim().chars().filter(|c| !c.is_control()).take(NAME_MAX).collect();
    if t.trim().is_empty() {
        fallback.to_string()
    } else {
        t.trim().to_string()
    }
}

/// Names that repeat get " 2", " 3", …: in a template a name is what makes two things the same.
fn unique(names: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut seen: BTreeMap<String, u32> = BTreeMap::new();
    names
        .into_iter()
        .map(|n| {
            let count = seen.entry(fold(&n)).or_insert(0);
            *count += 1;
            if *count == 1 {
                n
            } else {
                format!("{n} {count}")
            }
        })
        .collect()
}

/// The template of what the world holds now. `color` gives a Gruppe's colour as `#rrggbb`.
pub fn make(name: &str, world: &World, color: impl Fn(u8) -> String) -> Template {
    let mut gruppen: Vec<_> = world.gruppen.values().filter(|h| !h.deleted).map(|h| &h.value).collect();
    gruppen.sort_by(|a, b| super::search::natural(&a.name, &b.name));
    let team_names = unique(gruppen.iter().map(|g| clean(&g.name, "Gruppe")));
    let of: BTreeMap<&GruppeId, &String> = gruppen.iter().map(|g| &g.id).zip(team_names.iter()).collect();
    let teams = gruppen.iter().zip(&team_names).map(|(g, n)| Team { name: n.clone(), color: color(g.color) }).collect();
    let mut gebiete: Vec<_> =
        world.gebiete.values().filter(|h| !h.deleted && h.value.art == Art::Austeilen && h.value.parent.is_none()).map(|h| &h.value).collect();
    gebiete.sort_by(|a, b| super::search::natural(&a.name, &b.name));
    let area_names = unique(gebiete.iter().map(|g| clean(&g.name, "Gebiet")));
    let areas = gebiete
        .iter()
        .zip(area_names)
        .map(|(g, n)| Area { name: n, team: g.gruppe.as_ref().and_then(|id| of.get(id)).map(|s| s.to_string()).unwrap_or_default(), ring: g.ring.clone() })
        .collect();
    Template { format: FORMAT, version: VERSION, name: clean(name, "Vorlage"), teams, areas, rules: Rules::default() }
}

/// The file of a template.
pub fn to_text(t: &Template) -> String {
    serde_json::to_string_pretty(t).unwrap_or_default()
}

/// A file name that is safe everywhere: "Frühjahr 2027/Nord" → "fruhjahr-2027-nord.aktion.json".
pub fn file_name(name: &str) -> String {
    let folded = fold(name);
    let slug: String = folded.split(|c: char| !c.is_ascii_alphanumeric()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("-").chars().take(40).collect();
    format!("{}.aktion.json", if slug.is_empty() { "aktion" } else { slug.trim_end_matches('-') })
}

fn is_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

fn ring_of(v: &Value) -> Option<Vec<[f64; 2]>> {
    let points = v.as_array()?;
    if points.len() > MAX_POINTS {
        return None;
    }
    let mut ring: Vec<[f64; 2]> = Vec::with_capacity(points.len() + 1);
    for p in points {
        let xy = p.as_array()?;
        let (x, y) = (xy.first()?.as_f64()?, xy.get(1)?.as_f64()?);
        if xy.len() != 2 || !x.is_finite() || !y.is_finite() || !(-180.0..=180.0).contains(&x) || !(-90.0..=90.0).contains(&y) {
            return None;
        }
        ring.push([x, y]);
    }
    if ring.first() != ring.last() {
        ring.push(*ring.first()?);
    }
    // three corners at least
    (ring.len() >= 4).then_some(ring)
}

/// A file someone sends around is untrusted: shape, size, counts, names, colours and coordinates are checked, and the template is rebuilt
/// field by field so that nothing unknown comes in. The outlines are judged again by the rules when the plan is carried out.
pub fn parse(text: &str) -> Result<Template, String> {
    let bad = |s: &str| Err(s.to_string());
    if text.len() > MAX_BYTES {
        return bad("Die Datei ist zu groß für eine Vorlage.");
    }
    let Ok(raw) = serde_json::from_str::<Value>(text) else { return bad("Das ist keine gültige Vorlagen-Datei.") };
    if raw.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return bad("Das ist keine Vorlage für eine Aktion.");
    }
    if raw.get("version").and_then(Value::as_u64) != Some(VERSION) {
        return bad("Diese Vorlage stammt aus einer anderen Version.");
    }
    let (Some(teams_in), Some(areas_in)) = (raw.get("teams").and_then(Value::as_array), raw.get("areas").and_then(Value::as_array)) else {
        return bad("Das ist keine gültige Vorlagen-Datei.");
    };
    if teams_in.len() > MAX_TEAMS {
        return Err(format!("Eine Vorlage hat höchstens {MAX_TEAMS} Gruppen."));
    }
    if areas_in.is_empty() || areas_in.len() > MAX_AREAS {
        return Err(format!("Die Vorlage braucht 1 bis {MAX_AREAS} Gebiete."));
    }
    let mut teams = Vec::new();
    for t in teams_in {
        let (Some(name), Some(color)) = (t.get("name").and_then(Value::as_str), t.get("color").and_then(Value::as_str)) else {
            return bad("Eine Gruppe der Vorlage ist unvollständig.");
        };
        if name.trim().is_empty() || !is_color(color) {
            return bad("Eine Gruppe der Vorlage ist unvollständig.");
        }
        let name = clean(name, "Gruppe");
        if teams.iter().any(|x: &Team| fold(&x.name) == fold(&name)) {
            return Err(format!("Die Gruppe „{name}“ kommt doppelt vor."));
        }
        teams.push(Team { name, color: color.to_ascii_lowercase() });
    }
    let mut areas = Vec::new();
    for a in areas_in {
        let (Some(name), Some(ring)) = (a.get("name").and_then(Value::as_str), a.get("ring")) else { return bad("Ein Gebiet der Vorlage ist unvollständig.") };
        if name.trim().is_empty() {
            return bad("Ein Gebiet der Vorlage ist unvollständig.");
        }
        let name = clean(name, "Gebiet");
        let team = a.get("team").and_then(Value::as_str).map(str::trim).unwrap_or_default();
        let team = if team.is_empty() { String::new() } else { clean(team, "Gruppe") };
        if !team.is_empty() && !teams.iter().any(|t| fold(&t.name) == fold(&team)) {
            return Err(format!("Das Gebiet „{name}“ nennt eine Gruppe, die es in der Vorlage nicht gibt."));
        }
        let Some(ring) = ring_of(ring) else { return Err(format!("Der Umriss von „{name}“ ist ungültig.")) };
        if areas.iter().any(|x: &Area| fold(&x.name) == fold(&name)) {
            return Err(format!("Das Gebiet „{name}“ kommt doppelt vor."));
        }
        areas.push(Area { name, team, ring });
    }
    let name = clean(raw.get("name").and_then(Value::as_str).unwrap_or_default(), "Vorlage");
    let houses_only = raw.get("rules").and_then(|r| r.get("housesOnly")).and_then(Value::as_bool).unwrap_or(false);
    Ok(Template { format: FORMAT, version: VERSION, name, teams, areas, rules: Rules { houses_only } })
}

/// What loading a template would do in this world.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    /// Gruppen to make: name, colour (`#rrggbb`).
    pub new_gruppen: Vec<Team>,
    /// Gebiete to make, with the name of their Gruppe (empty: none).
    pub new_gebiete: Vec<Area>,
    /// Gebiete that are there by name and get the outline of the template: which, the new outline, its revision now.
    pub reshaped: Vec<(GebietId, Vec<[f64; 2]>, u64)>,
    /// Gebiete that are there with the same outline.
    pub same: usize,
    /// Gebiete of the world that are not in the template: they stay as they are.
    pub kept: usize,
}

impl Plan {
    pub fn is_empty(&self) -> bool {
        self.new_gruppen.is_empty() && self.new_gebiete.is_empty() && self.reshaped.is_empty()
    }
}

fn same_ring(a: &[[f64; 2]], b: &[[f64; 2]]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(p, q)| (p[0] - q[0]).abs() < 1e-7 && (p[1] - q[1]).abs() < 1e-7)
}

pub fn plan(t: &Template, world: &World) -> Plan {
    let gruppen: Vec<String> = world.gruppen.values().filter(|h| !h.deleted).map(|h| fold(&h.value.name)).collect();
    let gebiete: Vec<_> =
        world.gebiete.values().filter(|h| !h.deleted && h.value.art == Art::Austeilen && h.value.parent.is_none()).map(|h| &h.value).collect();
    let mut p = Plan { new_gruppen: t.teams.iter().filter(|team| !gruppen.contains(&fold(&team.name))).cloned().collect(), ..Plan::default() };
    for area in &t.areas {
        match gebiete.iter().find(|g| fold(&g.name) == fold(&area.name)) {
            Some(g) if same_ring(&g.ring, &area.ring) => p.same += 1,
            Some(g) => p.reshaped.push((g.id.clone(), area.ring.clone(), g.rev)),
            None => p.new_gebiete.push(area.clone()),
        }
    }
    p.kept = gebiete.iter().filter(|g| !t.areas.iter().any(|a| fold(&a.name) == fold(&g.name))).count();
    p
}

/// The colour of the palette nearest to `#rrggbb` (a template from v5 names any colour).
pub fn nearest(hex: &str, palette: &[&str]) -> u8 {
    let rgb = |s: &str| -> Option<[i32; 3]> {
        let n = u32::from_str_radix(s.strip_prefix('#')?, 16).ok()?;
        Some([(n >> 16) as i32 & 255, (n >> 8) as i32 & 255, n as i32 & 255])
    };
    let Some(c) = rgb(hex) else { return 0 };
    palette
        .iter()
        .enumerate()
        .filter_map(|(i, p)| Some((i, rgb(p)?)))
        .min_by_key(|(_, p)| (0..3).map(|k| (p[k] - c[k]).pow(2)).sum::<i32>())
        .map_or(0, |(i, _)| i as u8)
}

#[cfg(test)]
#[path = "template_tests.rs"]
mod tests;
