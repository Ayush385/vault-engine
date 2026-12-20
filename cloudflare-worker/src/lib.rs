mod ledger;

use ledger::{LedgerState, TransactionRequest};
use serde::{Deserialize, Serialize};
use worker::*;

const STATE_KEY: &str = "vault_engine_state_v1";
const UI_HTML: &str = include_str!("ui.html");

#[derive(Deserialize)]
struct CreateAccountRequest {
    id: String,
    owner: String,
}

#[derive(Serialize)]
struct ErrorBody {
    error: String,
}

fn json_response<T: Serialize>(data: &T, status: u16) -> Result<Response> {
    Ok(Response::from_json(data)?.with_status(status))
}

async fn load_state(env: &Env) -> Result<LedgerState> {
    let kv = env.kv("LEDGER_KV")?;
    match kv.get(STATE_KEY).text().await? {
        Some(raw) => Ok(serde_json::from_str(&raw).unwrap_or_else(|_| LedgerState::seeded())),
        None => {
            let seeded = LedgerState::seeded();
            save_state(env, &seeded).await?;
            Ok(seeded)
        }
    }
}

async fn save_state(env: &Env, state: &LedgerState) -> Result<()> {
    let kv = env.kv("LEDGER_KV")?;
    let raw = serde_json::to_string(state).map_err(|e| Error::RustError(e.to_string()))?;
    kv.put(STATE_KEY, &raw)?.execute().await?;
    Ok(())
}

#[event(fetch)]
pub async fn fetch(req: Request, env: Env, _ctx: Context) -> Result<Response> {
    let router = Router::new();

    router
        .get_async("/", |_req, _ctx| async move { Response::from_html(UI_HTML) })
        .get_async("/api/state", |_req, ctx| async move {
            let state = load_state(&ctx.env).await?;
            json_response(&state, 200)
        })
        .post_async("/api/accounts", |mut req, ctx| async move {
            let body: CreateAccountRequest = match req.json().await {
                Ok(v) => v,
                Err(_) => {
                    return json_response(
                        &ErrorBody {
                            error: "Invalid JSON payload".into(),
                        },
                        400,
                    );
                }
            };

            let mut state = load_state(&ctx.env).await?;
            match state.create_account(body.id, body.owner) {
                Ok(account) => {
                    save_state(&ctx.env, &state).await?;
                    json_response(&account, 201)
                }
                Err(e) => json_response(&ErrorBody { error: e.message() }, e.status_code()),
            }
        })
        .post_async("/api/transactions", |mut req, ctx| async move {
            let body: TransactionRequest = match req.json().await {
                Ok(v) => v,
                Err(_) => {
                    return json_response(
                        &ErrorBody {
                            error: "Invalid transaction JSON payload".into(),
                        },
                        400,
                    );
                }
            };

            let mut state = load_state(&ctx.env).await?;
            match state.apply_transaction(body) {
                Ok(entry) => {
                    save_state(&ctx.env, &state).await?;
                    json_response(&entry, 200)
                }
                Err(e) => json_response(&ErrorBody { error: e.message() }, e.status_code()),
            }
        })
        .post_async("/api/reset", |_req, ctx| async move {
            let seeded = LedgerState::seeded();
            save_state(&ctx.env, &seeded).await?;
            json_response(&seeded, 200)
        })
        .run(req, env)
        .await
}