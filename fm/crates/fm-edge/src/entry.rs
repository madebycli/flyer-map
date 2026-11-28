//! The Cloudflare entry: translate the platform's request, let the directory of 6 say who asks, hand the Aktion's paths to its object and
//! the pieces to Workers KV. Nothing here decides anything.
use crate::kdf_web::WebKdf;
use crate::{convert, pieces, stub::Aktionen};
use flyermap_host::{
    db::d1::D1Db,
    platform::{env_limiter, env_vars},
};
use fm_directory::{App, Env};
use worker::{event, Context, Date, Env as CfEnv, Method, Response, Result};

#[event(fetch)]
async fn fetch(mut req: worker::Request, cf: CfEnv, _ctx: Context) -> Result<Response> {
    let request = convert::request_of(&mut req).await?;
    let env = Env::new(
        Box::new(|| Date::now().as_millis()),
        Box::new(|| {
            use wasm_bindgen::JsCast;
            let mut bytes = [0u8; 32];
            let scope: web_sys::WorkerGlobalScope = js_sys::global().unchecked_into();
            scope.crypto().and_then(|c| c.get_random_values_with_u8_array(&mut bytes)).expect("crypto.getRandomValues");
            bytes
        }),
        Box::new(|line| worker::console_log!("{line}")),
        Box::new(|| format!("s-{:x}", (js_sys::Math::random() * 1e12) as u64)),
        env_limiter(cf.clone()),
        Box::new(WebKdf),
        &env_vars(cf.clone()),
    );
    let app = App::new(D1Db(cf.d1("DB")?), env).with_akteure(Aktionen { namespace: cf.durable_object("AKTION")? });
    if let Some(name) = pieces::name_in(request.path()) {
        let store = cf.kv("PIECES")?;
        return match req.method() {
            Method::Get | Method::Head => pieces::get(&store, name).await,
            Method::Put => pieces::put(&store, &app.db, &app.env, &request, name).await,
            _ => Response::error("method not allowed", 405),
        };
    }
    // a live connection is handed to the Aktion's object as a whole: a socket does not fit a `Response`
    if let Some(live) = app.live_link(&request).await {
        return match live {
            Ok(link) => app.akteure.upgrade(&link, &req).await,
            Err(failure) => convert::response_of(failure.response()),
        };
    }
    match app.handle(&request).await {
        Some(response) => convert::response_of(response),
        None => Response::error("Not found", 404),
    }
}
