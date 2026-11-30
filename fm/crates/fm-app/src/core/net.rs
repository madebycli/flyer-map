//! Talking to the server over HTTP: one function, same origin, the session in its cookie. Errors are kept as the status the server gave.
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Request, RequestCredentials, RequestInit, Response};

/// What came back: the status, and the body as bytes. `Err` when nothing came back (no network, no server).
pub async fn call(method: &str, path: &str, body: Option<Vec<u8>>, json: bool) -> Result<(u16, Vec<u8>), String> {
    let route = format!("{method} {}", route(path));
    let started = crate::diag::now();
    let out = fetch(method, path, body, json).await;
    let ms = crate::diag::now() - started;
    match &out {
        Ok((status, bytes)) => {
            fm_diag::count(&format!("net.{route}.{}xx", status / 100), 1);
            fm_diag::observe(&format!("net.{route}_ms"), ms);
            fm_diag::observe(&format!("net.{route}.bytes"), bytes.len() as f64);
            if *status >= 500 {
                fm_diag::emit(
                    fm_diag::Level::Warn,
                    "net",
                    Some("net.server"),
                    "Server antwortet mit Fehler",
                    &[("route", route.as_str().into()), ("status", u32::from(*status).into())],
                );
            }
        }
        Err(e) => {
            fm_diag::count("net.failed", 1);
            let mut fields = vec![("route", route.as_str().into()), ("ms", ms.round().into()), ("kind", failure_kind(e).into())];
            fields.extend(crate::diag::page_fields());
            fm_diag::emit(fm_diag::Level::Warn, "net", Some("net.failed"), "Anfrage ohne Antwort", &fields);
        }
    }
    out
}

/// What kind of failure a browser's error text names, without the text itself (it can hold addresses): the log needs the kind.
pub fn failure_kind(error: &str) -> &'static str {
    if error.contains("AbortError") {
        "abgebrochen"
    } else if error.contains("TimeoutError") {
        "Zeitüberschreitung"
    } else if error.contains("TypeError") || error.contains("NetworkError") || error.contains("Failed to fetch") || error.contains("Load failed") {
        "kein Netz oder gesperrt (CORS)"
    } else if error.contains("SecurityError") {
        "verboten (Sicherheit)"
    } else {
        "unbekannt"
    }
}

/// A path as a template: everything that looks like an id or a name becomes `:id`, the query goes (no ids, no names in a log).
pub fn route(path: &str) -> String {
    // another site (the map source): only that it was one
    if path.contains("://") {
        return "extern".into();
    }
    let path = path.split(['?', '#']).next().unwrap_or("");
    // only the words of our own paths stay; whatever else stands in a path (an id, a name) becomes ":id"
    const WORDS: [&str; 30] = [
        "v6",
        "v7",
        "aktionen",
        "organisations",
        "invites",
        "redeem",
        "pieces",
        "pins",
        "me",
        "session",
        "password",
        "logout",
        "devices",
        "people",
        "push",
        "snapshot",
        "marks",
        "notes",
        "catchup",
        "live",
        "passkeys",
        "passkey",
        "passkey-options",
        "register",
        "register-options",
        "totp",
        "recovery",
        "recovery-codes",
        "audit",
        "grants",
    ];
    path.split('/').map(|part| if part.is_empty() || WORDS.contains(&part) { part } else { ":id" }).collect::<Vec<_>>().join("/")
}

async fn fetch(method: &str, path: &str, body: Option<Vec<u8>>, json: bool) -> Result<(u16, Vec<u8>), String> {
    let init = RequestInit::new();
    init.set_method(method);
    init.set_credentials(RequestCredentials::SameOrigin);
    if let Some(bytes) = body {
        init.set_body(&js_sys::Uint8Array::from(bytes.as_slice()).into());
    }
    let request = Request::new_with_str_and_init(path, &init).map_err(|e| format!("{e:?}"))?;
    if json {
        let _ = request.headers().set("content-type", "application/json");
    }
    let window = web_sys::window().ok_or("no window")?;
    let answer = JsFuture::from(window.fetch_with_request(&request)).await.map_err(|e| format!("{e:?}"))?;
    let response: Response = answer.dyn_into().map_err(|_| "not a response")?;
    let buffer = JsFuture::from(response.array_buffer().map_err(|e| format!("{e:?}"))?).await.map_err(|e| format!("{e:?}"))?;
    Ok((response.status(), js_sys::Uint8Array::new(&buffer).to_vec()))
}

/// Why a request to another site brought no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failed {
    TimedOut,
    Other,
}

/// A form POST to another site (the map source): without cookies, given up after `wait_ms`. Counted like every request, as "extern".
pub async fn source(url: &str, form: String, wait_ms: u32) -> Result<(u16, Vec<u8>), Failed> {
    let started = crate::diag::now();
    let out = fetch_source(url, form, wait_ms).await;
    let ms = crate::diag::now() - started;
    match &out {
        Ok((status, bytes)) => {
            fm_diag::count(&format!("net.POST extern.{}xx", status / 100), 1);
            fm_diag::observe("net.POST extern_ms", ms);
            fm_diag::observe("net.POST extern.bytes", bytes.len() as f64);
            if *status >= 400 {
                fm_diag::emit(
                    fm_diag::Level::Warn,
                    "net",
                    Some("net.server"),
                    "Kartendatenquelle antwortet mit Fehler",
                    &[("status", u32::from(*status).into())],
                );
            }
        }
        Err(why) => {
            fm_diag::count("net.failed", 1);
            let text = if *why == Failed::TimedOut { "Kartendatenquelle: Zeitüberschreitung" } else { "Kartendatenquelle: keine Antwort" };
            fm_diag::emit(fm_diag::Level::Warn, "net", Some("net.failed"), text, &[("route", "POST extern".into()), ("ms", ms.round().into())]);
        }
    }
    out
}

async fn fetch_source(url: &str, form: String, wait_ms: u32) -> Result<(u16, Vec<u8>), Failed> {
    let window = web_sys::window().ok_or(Failed::Other)?;
    let abort = web_sys::AbortController::new().map_err(|_| Failed::Other)?;
    let init = RequestInit::new();
    init.set_method("POST");
    init.set_credentials(RequestCredentials::Omit);
    init.set_body(&form.into());
    init.set_signal(Some(&abort.signal()));
    let request = Request::new_with_str_and_init(url, &init).map_err(|_| Failed::Other)?;
    let _ = request.headers().set("content-type", "application/x-www-form-urlencoded");
    let timed_out = std::rc::Rc::new(std::cell::Cell::new(false));
    let (flag, stop) = (timed_out.clone(), abort.clone());
    let timer = wasm_bindgen::closure::Closure::once(move || {
        flag.set(true);
        stop.abort();
    });
    let id = window.set_timeout_with_callback_and_timeout_and_arguments_0(timer.as_ref().unchecked_ref(), wait_ms as i32).unwrap_or(0);
    let read = async {
        let answer = JsFuture::from(window.fetch_with_request(&request)).await.map_err(|_| ())?;
        let response: Response = answer.dyn_into().map_err(|_| ())?;
        let buffer = JsFuture::from(response.array_buffer().map_err(|_| ())?).await.map_err(|_| ())?;
        Ok::<_, ()>((response.status(), js_sys::Uint8Array::new(&buffer).to_vec()))
    };
    let out = read.await;
    window.clear_timeout_with_handle(id);
    drop(timer);
    out.map_err(|()| if timed_out.get() { Failed::TimedOut } else { Failed::Other })
}

/// A JSON request; the answer parsed as JSON (`Null` when it is none).
pub async fn json(method: &str, path: &str, body: Option<serde_json::Value>) -> Result<(u16, serde_json::Value), String> {
    let has_body = body.is_some();
    let (status, bytes) = call(method, path, body.map(|b| b.to_string().into_bytes()), has_body).await?;
    Ok((status, serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null)))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_route_keeps_no_id() {
        assert_eq!(super::route("/v6/aktionen/a_8f3k2/marks?gebiet=g-17"), "/v6/aktionen/:id/marks");
        assert_eq!(super::route("/v6/passkeys/register-options"), "/v6/passkeys/register-options");
        assert_eq!(super::route("/v6/invites/redeem"), "/v6/invites/redeem");
        // an id that looks like a word is an id all the same
        assert_eq!(super::route("/v6/aktionen/fruehjahr/snapshot"), "/v6/aktionen/:id/snapshot");
        assert_eq!(super::route("/pieces/c12.34.fm"), "/pieces/:id");
        assert_eq!(super::route("https://example.org/api/interpreter"), "extern");
    }

    #[test]
    fn a_failure_is_logged_by_its_kind_not_its_text() {
        assert_eq!(super::failure_kind("JsValue(TypeError: Failed to fetch\n at https://x/y?addr=Hauptstr. 3)"), "kein Netz oder gesperrt (CORS)");
        assert_eq!(super::failure_kind("JsValue(AbortError: The user aborted a request.)"), "abgebrochen");
        assert_eq!(super::failure_kind("something else"), "unbekannt");
    }
}
