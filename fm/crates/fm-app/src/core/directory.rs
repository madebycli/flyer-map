//! The directory of the server (who someone is, which Aktionen they may enter, the people of an Aktion), in the app's terms. The answers of
//! the directory are read as they are; nothing about rights is decided here.
use super::{net, Core};
use fm_protocol::{Invite, People, PeopleAsk, Person};
use fm_rights::{AccessSet, Grant};
use serde::Deserialize;
use serde_json::{json, Value};

/// The person signed in on this device.
#[derive(Clone, Debug, PartialEq, serde::Serialize, Deserialize)]
pub struct Me {
    pub id: String,
    pub name: String,
    pub access: AccessSet,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, Deserialize)]
pub struct AktionRow {
    pub id: String,
    pub org_id: String,
    pub name: String,
}

/// Is there a server, and who is signed in? `Err`: no server answers here (the app was opened from files: only the try-out works).
pub async fn me() -> Result<Option<Me>, ()> {
    match net::json("GET", "/v6/me", None).await {
        Ok((200, v)) => {
            let grants: Vec<Grant> = v["grants"].as_array().into_iter().flatten().filter_map(|g| serde_json::from_value(g.clone()).ok()).collect();
            let id = v["person"]["id"].as_str().unwrap_or_default().to_string();
            let name = v["person"]["display_name"].as_str().or(v["person"]["handle"].as_str()).unwrap_or_default().to_string();
            Ok(Some(Me { id, name, access: AccessSet::new(grants) }))
        }
        Ok((401, _)) => Ok(None),
        _ => Err(()),
    }
}

/// The directory's reason in the app's words.
fn words(v: &Value) -> String {
    match v["error"]["code"].as_str().unwrap_or("") {
        "invalid_credentials" => "Name oder Passwort stimmen nicht.".into(),
        "second_factor_required" => "Dieses Konto braucht zusätzlich den Code aus der Authenticator-App.".into(),
        "invite_invalid" => "Diesen Code gibt es nicht, oder er ist abgelaufen.".into(),
        "rate_limited" | "too_many_attempts" => "Zu viele Versuche. Bitte warte kurz.".into(),
        "" => "Der Server antwortet gerade nicht.".into(),
        other => format!("Das ging nicht ({other})."),
    }
}

pub async fn sign_in(handle: &str, password: &str) -> Result<(), String> {
    match net::json("POST", "/v6/session/password", Some(json!({ "handle": handle, "password": password, "label": "Flyer Map" }))).await {
        Ok((200, _)) => Ok(()),
        Ok((_, v)) => Err(words(&v)),
        Err(_) => Err(words(&Value::Null)),
    }
}

pub async fn redeem(code: &str, name: &str) -> Result<(), String> {
    match net::json("POST", "/v6/invites/redeem", Some(json!({ "code": code, "display_name": name }))).await {
        Ok((200, _)) => Ok(()),
        Ok((_, v)) => Err(words(&v)),
        Err(_) => Err(words(&Value::Null)),
    }
}

pub async fn sign_out() {
    let _ = net::json("POST", "/v6/session/logout", Some(json!({}))).await;
}

pub async fn aktionen() -> Vec<AktionRow> {
    match net::json("GET", "/v6/aktionen", None).await {
        Ok((200, v)) => serde_json::from_value(v["aktionen"].clone()).unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// A new Aktion in an Organisation (P3): for who may manage the Aktionen there; the directory decides.
pub async fn create_aktion(org: &str, name: &str) -> Result<AktionRow, String> {
    match net::json("POST", "/v6/aktionen", Some(json!({ "org_id": org, "name": name }))).await {
        Ok((201, v)) => serde_json::from_value(v["aktion"].clone()).map_err(|_| words(&Value::Null)),
        Ok((_, v)) => Err(words(&v)),
        Err(_) => Err(words(&Value::Null)),
    }
}

/// A new name for an Aktion (P3).
pub async fn rename_aktion(id: &str, name: &str) -> Result<(), String> {
    match net::json("PATCH", &format!("/v6/aktionen/{id}"), Some(json!({ "name": name }))).await {
        Ok((200, _)) => Ok(()),
        Ok((_, v)) => Err(words(&v)),
        Err(_) => Err(words(&Value::Null)),
    }
}

/// May this person manage the Aktionen of an Organisation, or this Aktion (owner, admin)? A hint for the screens; the directory decides.
pub fn may_manage(me_access: &fm_rights::AccessSet, org: &str, aktion: Option<&str>) -> bool {
    let org = fm_rights::OrgId::new(org);
    let resource = match aktion {
        Some(a) => fm_rights::Resource::aktion(&org, &fm_rights::AktionId::new(a)),
        None => fm_rights::Resource::organisation(&org),
    };
    fm_rights::decide(me_access, crate::core::now(), fm_rights::Action::ManageAktion, &resource).is_allowed()
}

/// Load the people of the Aktion and the open invitations, and keep them for the screens.
pub fn refresh(core: Core) {
    let Some(aktion) = core.peek_remote(|r| r.aktion.clone()) else { return };
    // the people of an Aktion are listed for who may manage them; nobody else asks
    if !core.peek(|i| crate::app::rights::may_manage_people(&i.device, super::now())).unwrap_or(false) {
        return;
    }
    wasm_bindgen_futures::spawn_local(async move {
        let people = net::json("GET", &format!("/v6/aktionen/{aktion}/people"), None).await;
        let invites = net::json("GET", &format!("/v6/invites?aktion={aktion}"), None).await;
        core.with_remote(move |r| {
            let mut list: Vec<Person> = Vec::new();
            r.grant_ids.clear();
            if let Ok((200, v)) = people {
                for row in v["people"].as_array().into_iter().flatten() {
                    let person = row["person_id"].as_str().unwrap_or_default().to_string();
                    let name = row["display_name"].as_str().unwrap_or_default().to_string();
                    let grant: Option<Grant> =
                        serde_json::from_value(json!({ "role": row["role"], "scope": row["scope"], "not_after": row["not_after"] })).ok();
                    let at = match list.iter().position(|p| p.principal == person) {
                        Some(at) => at,
                        None => {
                            list.push(Person { principal: person.clone(), name, grants: Vec::new() });
                            list.len() - 1
                        }
                    };
                    if let Some(g) = grant {
                        list[at].grants.push(g.clone());
                        let id = row["grant_id"].as_str().unwrap_or_default().to_string();
                        r.grant_ids.push((person.clone(), g, id));
                    }
                }
            }
            let mut open: Vec<Invite> = Vec::new();
            if let Ok((200, v)) = invites {
                for row in v["invites"].as_array().into_iter().flatten().filter(|i| i["revoked_at"].is_null()) {
                    let (Some(role), Some(scope)) = (serde_json::from_value(row["role"].clone()).ok(), serde_json::from_value(row["scope"].clone()).ok())
                    else {
                        continue;
                    };
                    let id = row["id"].as_str().unwrap_or_default().to_string();
                    let code = r.codes.get(&id).cloned().unwrap_or_default();
                    open.push(Invite {
                        id,
                        code,
                        role,
                        scope,
                        not_after: row["not_after"].as_u64().unwrap_or(0),
                        by: row["created_by"].as_str().unwrap_or_default().into(),
                        label: row["label"].as_str().filter(|l| *l != "Einladung").unwrap_or_default().into(),
                    });
                }
            }
            r.people = Some(People { people: list, invites: open });
        });
    });
}

/// Ask the directory to change something; the list is loaded again afterwards.
pub fn ask(core: Core, ask: PeopleAsk) {
    let Some((aktion, grant_of)) = core.peek_remote(|r| {
        let grant_of = match &ask {
            PeopleAsk::Revoke { principal, grant } => r.grant_ids.iter().find(|(p, g, _)| p == principal && g == grant).map(|(_, _, id)| id.clone()),
            _ => None,
        };
        (r.aktion.clone(), grant_of)
    }) else {
        return;
    };
    wasm_bindgen_futures::spawn_local(async move {
        let answer = match ask {
            PeopleAsk::List => Ok((200, Value::Null)),
            PeopleAsk::Invite { role, scope, label } => net::json("POST", "/v6/invites", Some(json!({ "role": role, "scope": scope, "label": label }))).await,
            PeopleAsk::Change { id, label, valid_days } => {
                let hours = valid_days.map(|d| d * 24);
                net::json("PATCH", &format!("/v6/invites/{id}"), Some(json!({ "label": label, "valid_hours": hours }))).await
            }
            PeopleAsk::Withdraw { id } => net::json("DELETE", &format!("/v6/invites/{id}"), None).await,
            PeopleAsk::Revoke { .. } => match grant_of {
                Some(id) => net::json("DELETE", &format!("/v6/grants/{id}"), None).await,
                None => Ok((404, Value::Null)),
            },
        };
        match answer {
            Ok((200 | 201, v)) => {
                // the code is shown once: keep it on this device for this list
                if let (Some(id), Some(code)) = (v["invite"]["id"].as_str(), v["code"].as_str()) {
                    let (id, code) = (id.to_string(), code.replace('-', ""));
                    core.with_remote(move |r| {
                        r.codes.insert(id, code);
                    });
                }
                core.say_done("Erledigt");
            }
            Ok((_, v)) => core.say(&words(&v)),
            Err(_) => core.say("Der Server antwortet gerade nicht."),
        }
        let _ = aktion;
        refresh(core);
    });
}

const LAST: &str = "fm7/last";

/// Remember the Aktion opened last on this device, and as whom: without network the app goes on there.
pub fn remember(aktion: &AktionRow, me: &Me) {
    if let Some(store) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = store.set_item(LAST, &json!({ "aktion": aktion, "me": me }).to_string());
    }
}

pub fn last() -> Option<(AktionRow, Me)> {
    let text = web_sys::window()?.local_storage().ok().flatten()?.get_item(LAST).ok().flatten()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    Some((serde_json::from_value(v["aktion"].clone()).ok()?, serde_json::from_value(v["me"].clone()).ok()?))
}

pub fn forget() {
    if let Some(store) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = store.remove_item(LAST);
    }
}
