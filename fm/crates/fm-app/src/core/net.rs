//! Talking to the server over HTTP: one function, same origin, the session in its cookie. Errors are kept as the status the server gave.
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Request, RequestCredentials, RequestInit, Response};

/// What came back: the status, and the body as bytes. `Err` when nothing came back (no network, no server).
pub async fn call(method: &str, path: &str, body: Option<Vec<u8>>, json: bool) -> Result<(u16, Vec<u8>), String> {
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

/// A JSON request; the answer parsed as JSON (`Null` when it is none).
pub async fn json(method: &str, path: &str, body: Option<serde_json::Value>) -> Result<(u16, serde_json::Value), String> {
    let has_body = body.is_some();
    let (status, bytes) = call(method, path, body.map(|b| b.to_string().into_bytes()), has_body).await?;
    Ok((status, serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null)))
}
