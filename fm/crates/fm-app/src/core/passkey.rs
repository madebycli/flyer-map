//! Passkeys: signing in without a password, and adding one to the account. The server makes the challenge and checks the answer
//! (`flyermap-server`'s passkey ceremony); the browser does the cryptography; this file carries the one to the other.
use super::net;
use serde_json::{json, Value};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(module = "/js/passkey.js")]
extern "C" {
    fn supported() -> bool;
    #[wasm_bindgen(catch)]
    async fn create(options: &str) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn get(options: &str) -> Result<JsValue, JsValue>;
}

/// Can this browser use passkeys?
pub fn available() -> bool {
    supported()
}

fn said(v: &Value) -> String {
    match v["error"]["code"].as_str().unwrap_or("") {
        "invalid_credentials" => "Dieser Passkey ist hier nicht bekannt.".into(),
        "conflict" => "Dieser Passkey ist schon hinterlegt.".into(),
        "" => "Der Server antwortet gerade nicht.".into(),
        other => format!("Das ging nicht ({other})."),
    }
}

/// Sign in with a passkey of this device.
pub async fn sign_in() -> Result<(), String> {
    let (status, v) = net::json("POST", "/v6/session/passkey-options", Some(json!({}))).await.map_err(|_| said(&Value::Null))?;
    if status != 200 {
        return Err(said(&v));
    }
    // the person may cancel the browser's dialog: that is no error worth words
    let answer = get(&v["options"].to_string()).await.map_err(|_| "Abgebrochen.".to_string())?;
    let mut body: Value = serde_json::from_str(&answer.as_string().unwrap_or_default()).map_err(|_| "Abgebrochen.".to_string())?;
    body["challenge_id"] = v["challenge_id"].clone();
    body["label"] = json!("Flyer Map");
    match net::json("POST", "/v6/session/passkey", Some(body)).await {
        Ok((200, _)) => Ok(()),
        Ok((_, v)) => Err(said(&v)),
        Err(_) => Err(said(&Value::Null)),
    }
}

/// Add a passkey of this device to the account of who is signed in.
pub async fn add() -> Result<(), String> {
    let (status, v) = net::json("POST", "/v6/passkeys/register-options", Some(json!({}))).await.map_err(|_| said(&Value::Null))?;
    if status != 200 {
        return Err(said(&v));
    }
    let answer = create(&v["options"].to_string()).await.map_err(|_| "Abgebrochen.".to_string())?;
    let mut body: Value = serde_json::from_str(&answer.as_string().unwrap_or_default()).map_err(|_| "Abgebrochen.".to_string())?;
    body["challenge_id"] = v["challenge_id"].clone();
    body["label"] = json!("Dieses Gerät");
    match net::json("POST", "/v6/passkeys/register", Some(body)).await {
        Ok((201, _)) => Ok(()),
        Ok((_, v)) => Err(said(&v)),
        Err(_) => Err(said(&Value::Null)),
    }
}
