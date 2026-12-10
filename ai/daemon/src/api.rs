//! Local HTTP API (loopback only, bearer-token authenticated).

use crate::agent::{self, ChatInput, Event};
use crate::state::State;
use crate::tools;
use crate::writer::WriteInput;
use axum::body::{Body, Bytes};
use axum::extract::{Path, Query, Request, State as AxState};
use axum::http::{header, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use futures_util::stream;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::Arc;
use tokio::sync::mpsc;

type S = AxState<Arc<State>>;

pub fn router(state: Arc<State>) -> Router {
    let authed = Router::new()
        .route("/v1/status", get(status))
        .route("/v1/hardware", get(hardware))
        .route("/v1/profiles", get(profiles))
        .route("/v1/models", get(models))
        .route("/v1/models/pull", post(pull))
        .route("/v1/models/import", post(import_model))
        .route("/v1/models/remove", post(remove_model))
        .route("/v1/chat", post(chat))
        .route("/v1/write", post(write))
        .route("/v1/conversations", get(conversations))
        .route(
            "/v1/conversations/:id",
            get(conversation).delete(delete_conversation),
        )
        .route("/v1/memory/facts", get(facts).post(add_fact))
        .route("/v1/memory/facts/:id", delete(delete_fact))
        .route("/v1/documents", get(documents))
        .route("/v1/documents/index", post(index_documents))
        .route("/v1/documents/search", post(search_documents))
        .route("/v1/tools", get(list_tools))
        .route("/v1/tools/:name", post(invoke_tool))
        .route("/v1/actions", get(list_actions))
        .route("/v1/actions/:id/confirm", post(confirm_action))
        .route("/v1/actions/:id/reject", post(reject_action))
        .route("/v1/audit", get(audit))
        .route_layer(middleware::from_fn_with_state(state.clone(), auth));
    Router::new()
        .route("/v1/health", get(health))
        .merge(authed)
        .with_state(state)
}

fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

async fn auth(AxState(st): S, req: Request, next: Next) -> Response {
    let ok = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .is_some_and(|t| ct_eq(t.trim().as_bytes(), st.token.as_bytes()));
    if ok {
        next.run(req).await
    } else {
        (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "missing or invalid token" })),
        )
            .into_response()
    }
}

struct ApiError(StatusCode, String);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}

fn internal<E: std::fmt::Display>(e: E) -> ApiError {
    ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
}

type ApiResult<T> = Result<Json<T>, ApiError>;

/// Streams values from a channel as NDJSON.
fn ndjson<T: Serialize + Send + 'static>(rx: mpsc::Receiver<T>) -> Response {
    let s = stream::unfold(rx, |mut rx| async move {
        rx.recv().await.map(|ev| {
            let mut line = serde_json::to_vec(&ev).unwrap_or_default();
            line.push(b'\n');
            (Ok::<_, std::convert::Infallible>(Bytes::from(line)), rx)
        })
    });
    Response::builder()
        .header(header::CONTENT_TYPE, "application/x-ndjson")
        .header(header::CACHE_CONTROL, "no-cache")
        .body(Body::from_stream(s))
        .unwrap()
}

async fn engine_info(st: &State) -> Value {
    let engine = st.local.health().await;
    json!({
        "engine": st.local.name(),
        "engine_ok": engine.is_ok(),
        "engine_version": engine.as_ref().ok(),
        "engine_error": engine.as_ref().err().map(|e| e.to_string()),
    })
}

async fn health(AxState(st): S) -> Json<Value> {
    let mut v = engine_info(&st).await;
    v["status"] = json!("ok");
    v["version"] = json!(bruno_core::VERSION);
    Json(v)
}

async fn status(AxState(st): S) -> Json<Value> {
    let mut v = engine_info(&st).await;
    let hw = st.hardware.read().unwrap().clone();
    v["version"] = json!(bruno_core::VERSION);
    v["online"] = json!(st.connectivity.is_online().await);
    v["online_provider"] = json!(st.online_backend.is_some());
    v["profile"] = json!(st.profile());
    v["recommendation"] = json!(st.catalog.recommend(&hw));
    v["installed_models"] = json!(st.local.list_models().await.unwrap_or_default());
    v["pending_actions"] = json!(st.pending.lock().unwrap().len());
    Json(v)
}

async fn hardware(AxState(st): S) -> Json<Value> {
    let hw = crate::hardware::detect(&st.data_dir);
    *st.hardware.write().unwrap() = hw.clone();
    Json(json!({ "hardware": hw, "recommendation": st.catalog.recommend(&hw) }))
}

async fn profiles(AxState(st): S) -> Json<Value> {
    let hw = st.hardware.read().unwrap().clone();
    Json(
        json!({ "profiles": st.catalog.profiles, "models": st.catalog.models, "recommendation": st.catalog.recommend(&hw), "active": st.profile().id }),
    )
}

async fn models(AxState(st): S) -> ApiResult<Value> {
    let m = st
        .local
        .list_models()
        .await
        .map_err(|e| ApiError(StatusCode::SERVICE_UNAVAILABLE, e.to_string()))?;
    let running = match &st.local {
        crate::providers::Backend::Managed(b) => b.running().await,
        _ => vec![],
    };
    Ok(Json(
        json!({ "engine": st.local.name(), "models": m, "running": running }),
    ))
}

#[derive(Deserialize)]
struct ImportInput {
    path: String,
    name: String,
}

/// Imports a GGUF file (e.g. from a USB drive) — managed llama.cpp only.
/// The source must be inside the AI sandbox or on removable media.
async fn import_model(AxState(st): S, Json(i): Json<ImportInput>) -> ApiResult<Value> {
    let crate::providers::Backend::Managed(b) = &st.local else {
        return Err(ApiError(
            StatusCode::BAD_REQUEST,
            "model import is only available with the managed llama.cpp engine".into(),
        ));
    };
    let raw = std::path::Path::new(&i.path);
    let canonical = raw
        .canonicalize()
        .map_err(|e| ApiError(StatusCode::BAD_REQUEST, format!("{}: {e}", raw.display())))?;
    let removable = ["/run/media", "/media", "/mnt"]
        .iter()
        .any(|m| canonical.starts_with(m));
    let src = if removable {
        canonical
    } else {
        st.policy
            .check_path(raw, true)
            .map_err(|e| ApiError(StatusCode::FORBIDDEN, e.to_string()))?
    };
    let name = i.name.trim();
    if name.is_empty() {
        return Err(ApiError(StatusCode::BAD_REQUEST, "empty model name".into()));
    }
    let dest = b
        .import(&src, name)
        .map_err(|e| ApiError(StatusCode::BAD_REQUEST, e.to_string()))?;
    let _ = st.audit.record(
        "user",
        "model_import",
        &format!("{} -> {}", src.display(), dest.display()),
        "allow",
        "ok",
    );
    Ok(Json(json!({ "imported": name, "path": dest })))
}

#[derive(Deserialize)]
struct NameInput {
    name: String,
}

async fn remove_model(AxState(st): S, Json(i): Json<NameInput>) -> ApiResult<Value> {
    let crate::providers::Backend::Managed(b) = &st.local else {
        return Err(ApiError(
            StatusCode::BAD_REQUEST,
            "use the engine's own tools to remove models (e.g. `ollama rm`)".into(),
        ));
    };
    let removed = b
        .remove(&i.name)
        .map_err(|e| ApiError(StatusCode::BAD_REQUEST, e.to_string()))?;
    let _ = st.audit.record(
        "user",
        "model_remove",
        &i.name,
        "allow",
        if removed { "ok" } else { "not found" },
    );
    Ok(Json(json!({ "removed": removed })))
}

#[derive(Deserialize)]
struct PullInput {
    model: String,
}

async fn pull(AxState(st): S, Json(input): Json<PullInput>) -> Response {
    let (tx, rx) = mpsc::channel::<Value>(64);
    let _ = st
        .audit
        .record("user", "model_pull", &input.model, "allow", "started");
    tokio::spawn(async move {
        let (ptx, mut prx) = mpsc::channel(64);
        let tx2 = tx.clone();
        let fwd = tokio::spawn(async move {
            while let Some(p) = prx.recv().await {
                let _ = tx2.send(json!(p)).await;
            }
        });
        let r = st.local.pull(&input.model, &ptx).await;
        drop(ptx);
        let _ = fwd.await;
        let _ = tx
            .send(match r {
                Ok(()) => json!({ "status": "success", "done": true }),
                Err(e) => json!({ "status": "error", "error": e.to_string(), "done": true }),
            })
            .await;
    });
    ndjson(rx)
}

async fn chat(AxState(st): S, Json(input): Json<ChatInput>) -> Response {
    let (tx, rx) = mpsc::channel::<Event>(256);
    tokio::spawn(agent::run_chat(st, input, tx));
    ndjson(rx)
}

async fn write(AxState(st): S, Json(input): Json<WriteInput>) -> Response {
    let (tx, rx) = mpsc::channel::<Event>(256);
    tokio::spawn(agent::run_chat(st, input.into_chat(), tx));
    ndjson(rx)
}

#[derive(Deserialize)]
struct Limit {
    limit: Option<usize>,
}

async fn conversations(AxState(st): S, Query(q): Query<Limit>) -> ApiResult<Value> {
    Ok(Json(
        json!({ "conversations": st.memory.list_conversations(q.limit.unwrap_or(50)).map_err(internal)? }),
    ))
}

async fn conversation(AxState(st): S, Path(id): Path<String>) -> ApiResult<Value> {
    if !st.memory.conversation_exists(&id).map_err(internal)? {
        return Err(ApiError(
            StatusCode::NOT_FOUND,
            "conversation not found".into(),
        ));
    }
    Ok(Json(
        json!({ "id": id, "messages": st.memory.history(&id, 1000).map_err(internal)? }),
    ))
}

async fn delete_conversation(AxState(st): S, Path(id): Path<String>) -> ApiResult<Value> {
    Ok(Json(
        json!({ "deleted": st.memory.delete_conversation(&id).map_err(internal)? }),
    ))
}

async fn facts(AxState(st): S) -> ApiResult<Value> {
    Ok(Json(
        json!({ "facts": st.memory.facts().map_err(internal)? }),
    ))
}

#[derive(Deserialize)]
struct FactInput {
    content: String,
}

async fn add_fact(AxState(st): S, Json(f): Json<FactInput>) -> ApiResult<Value> {
    if f.content.trim().is_empty() {
        return Err(ApiError(StatusCode::BAD_REQUEST, "empty fact".into()));
    }
    Ok(Json(
        json!({ "id": st.memory.add_fact(&f.content).map_err(internal)? }),
    ))
}

async fn delete_fact(AxState(st): S, Path(id): Path<i64>) -> ApiResult<Value> {
    Ok(Json(
        json!({ "deleted": st.memory.delete_fact(id).map_err(internal)? }),
    ))
}

async fn documents(AxState(st): S) -> ApiResult<Value> {
    Ok(Json(
        json!({ "documents": st.memory.documents().map_err(internal)? }),
    ))
}

#[derive(Deserialize)]
struct PathInput {
    path: String,
}

async fn index_documents(AxState(st): S, Json(p): Json<PathInput>) -> ApiResult<Value> {
    let path = bruno_core::paths::expand_tilde(&p.path);
    let r = agent::index_path(&st, &path)
        .await
        .map_err(|e| ApiError(StatusCode::BAD_REQUEST, e))?;
    Ok(Json(json!(r)))
}

#[derive(Deserialize)]
struct QueryInput {
    query: String,
    limit: Option<usize>,
}

async fn search_documents(AxState(st): S, Json(q): Json<QueryInput>) -> Json<Value> {
    Json(json!({ "hits": agent::retrieve(&st, &q.query, q.limit.unwrap_or(8)).await }))
}

async fn list_tools(AxState(st): S) -> Json<Value> {
    let list: Vec<Value> = tools::all()
        .into_iter()
        .map(|t| json!({ "name": t.name, "description": t.description, "risk": t.risk, "decision": st.policy.decide(t.name, t.risk), "parameters": t.parameters }))
        .collect();
    Json(json!({ "tools": list }))
}

#[derive(Deserialize)]
struct ToolInput {
    #[serde(default)]
    args: Value,
}

/// Direct invocation by the user (UI/CLI): the user is the actor, so
/// "ask" tools run immediately; "deny" still applies.
async fn invoke_tool(
    AxState(st): S,
    Path(name): Path<String>,
    Json(i): Json<ToolInput>,
) -> ApiResult<Value> {
    if tools::find(&name).is_none() {
        return Err(ApiError(
            StatusCode::NOT_FOUND,
            format!("unknown tool '{name}'"),
        ));
    }
    Ok(Json(json!(
        tools::invoke(&st, &name, &i.args, "user", true).await
    )))
}

async fn list_actions(AxState(st): S) -> Json<Value> {
    let p = st.pending.lock().unwrap();
    let list: Vec<Value> = p
        .values()
        .map(|a| json!({ "id": a.id, "tool": a.tool, "args": a.args, "summary": tools::summarize(&a.tool, &a.args), "age_secs": a.created.elapsed().as_secs() }))
        .collect();
    Json(json!({ "actions": list }))
}

async fn confirm_action(AxState(st): S, Path(id): Path<String>) -> ApiResult<Value> {
    match tools::confirm(&st, &id).await {
        Some((tool, r)) => Ok(Json(json!({ "tool": tool, "result": r }))),
        None => Err(ApiError(
            StatusCode::NOT_FOUND,
            "no such pending action (it may have expired)".into(),
        )),
    }
}

async fn reject_action(AxState(st): S, Path(id): Path<String>) -> ApiResult<Value> {
    Ok(Json(json!({ "rejected": tools::reject(&st, &id) })))
}

async fn audit(AxState(st): S, Query(q): Query<Limit>) -> ApiResult<Value> {
    Ok(Json(
        json!({ "entries": st.audit.recent(q.limit.unwrap_or(100).min(1000)).map_err(internal)? }),
    ))
}
