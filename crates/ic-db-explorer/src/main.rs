//! Read-only HTTP view of one command-scoped IC DB qualification fixture.
mod relations;
use axum::{
    Json, Router,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    routing::get,
};
use ic_db_cli::{
    ConsolePage, SchemaResponse,
    fixture_codec::{self, Direction, MAX_BYTES},
};
use ic_testkit::pocket_ic::{CanisterId, nonblocking::PocketIc};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::sync::Arc;
use tower_http::services::ServeDir;

type Failure = (StatusCode, String);
const ADDRESS: &str = "127.0.0.1:4175";

#[derive(Clone)]
struct Fixture {
    pic: Arc<PocketIc>,
    canister: CanisterId,
}

impl Fixture {
    async fn read<T: DeserializeOwned>(
        &self,
        name: &str,
        method: u64,
        arg: &impl Serialize,
    ) -> Result<T, Failure> {
        let bytes = fixture_codec::encode(arg, method, Direction::Request, MAX_BYTES)
            .map_err(|e| (StatusCode::BAD_REQUEST, e.into()))?;
        let reply = self
            .pic
            .query_call(self.canister, CanisterId::anonymous(), name, bytes)
            .await
            .map_err(|e| (StatusCode::BAD_GATEWAY, format!("{e:?}")))?;
        fixture_codec::decode(&reply, method, Direction::Response, MAX_BYTES)
            .map_err(|e| (StatusCode::BAD_GATEWAY, e.into()))
    }
}

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
enum Store {
    #[default]
    RecordsStore,
    RpgStore,
}

async fn stores() -> Json<[Store; 2]> {
    Json([Store::RecordsStore, Store::RpgStore])
}

#[derive(Deserialize)]
struct StoreRequest {
    #[serde(default)]
    store: Store,
}

async fn schema(
    State(fixture): State<Fixture>,
    Query(request): Query<StoreRequest>,
) -> Result<Json<SchemaResponse>, Failure> {
    match request.store {
        Store::RecordsStore => fixture.read("schema", 2, &None::<String>).await,
        Store::RpgStore => fixture.read("rpg_schema", 152, &()).await,
    }
    .map(Json)
}

#[derive(Deserialize)]
struct PageRequest {
    #[serde(default)]
    store: Store,
    field: Option<String>,
    value: Option<String>,
    entity: String,
    after: Option<String>,
}

fn decode_cursor(after: Option<&str>) -> Result<Option<Vec<u8>>, Failure> {
    after
        .map(|hex| {
            if hex.is_empty() || hex.len() % 2 != 0 || !hex.is_ascii() || hex.len() > MAX_BYTES * 2
            {
                return Err((StatusCode::BAD_REQUEST, "Invalid cursor".into()));
            }
            (0..hex.len())
                .step_by(2)
                .map(|i| {
                    u8::from_str_radix(&hex[i..i + 2], 16)
                        .map_err(|_| (StatusCode::BAD_REQUEST, "Invalid cursor".into()))
                })
                .collect::<Result<Vec<_>, _>>()
        })
        .transpose()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DocumentRequest {
    entry_id: Option<u64>,
    take: u8,
    #[serde(default)]
    include_entry: bool,
    after: Option<String>,
}

async fn documents(
    State(fixture): State<Fixture>,
    Query(request): Query<DocumentRequest>,
) -> Result<Json<relations::DocumentPage>, Failure> {
    let query = relations::Documents {
        entry_id: request.entry_id,
        take: request.take,
        include_entry: request.include_entry,
        after: decode_cursor(request.after.as_deref())?,
    };
    fixture
        .read::<Result<_, String>>("explorer_documents", 154, &query)
        .await?
        .map(Json)
        .map_err(|e| (StatusCode::UNPROCESSABLE_ENTITY, e))
}

async fn entry(
    State(fixture): State<Fixture>,
    axum::extract::Path(id): axum::extract::Path<u64>,
) -> Result<Json<relations::EntryRow>, Failure> {
    fixture
        .read::<Result<Option<_>, String>>("explorer_entry", 155, &id)
        .await?
        .map_err(|e| (StatusCode::UNPROCESSABLE_ENTITY, e))?
        .map(Json)
        .ok_or((StatusCode::NOT_FOUND, "Unknown entry".into()))
}

async fn records(
    State(fixture): State<Fixture>,
    Query(page): Query<PageRequest>,
) -> Result<Json<ConsolePage>, Failure> {
    let cursor = decode_cursor(page.after.as_deref())?;
    let filter = match (page.field, page.value) {
        (None, None) => None,
        (Some(field), Some(value)) if value.len() <= 64 => Some((field, value)),
        _ => {
            return Err((
                StatusCode::BAD_REQUEST,
                "Supply a filter field and a value up to 64 bytes".into(),
            ));
        }
    };
    match page.store {
        Store::RecordsStore if filter.is_none() => {
            fixture
                .read::<Result<ConsolePage, String>>("browse", 151, &(page.entity, cursor))
                .await?
        }
        Store::RecordsStore => {
            return Err((
                StatusCode::BAD_REQUEST,
                "Filtering is available in RpgStore".into(),
            ));
        }
        Store::RpgStore => {
            fixture
                .read("rpg_browse", 153, &(page.entity, cursor, filter))
                .await?
        }
    }
    .map(Json)
    .map_err(|e| (StatusCode::UNPROCESSABLE_ENTITY, e))
}

async fn shutdown() {
    #[cfg(unix)]
    {
        let mut terminate =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                .expect("listen for termination");
        tokio::select! { _ = tokio::signal::ctrl_c() => {}, _ = terminate.recv() => {} }
    }
    #[cfg(not(unix))]
    let _ = tokio::signal::ctrl_c().await;
}

async fn serve(
    listener: tokio::net::TcpListener,
    fixture: Fixture,
    mode: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let assets = if let Some(directory) = std::env::var_os("IC_DB_EXPLORER_UI") {
        Router::new().fallback_service(ServeDir::new(directory))
    } else {
        Router::new()
            .route(
                "/",
                get(async || axum::response::Html(include_str!("../bundle/index.html"))),
            )
            .route(
                "/assets/app.js",
                get(async || {
                    (
                        [("content-type", "text/javascript")],
                        include_str!("../bundle/assets/app.js"),
                    )
                }),
            )
            .route(
                "/assets/index.css",
                get(async || {
                    (
                        [("content-type", "text/css")],
                        include_str!("../bundle/assets/index.css"),
                    )
                }),
            )
    };
    let app = Router::new().route("/api/records-store/documents", get(documents)).route("/api/records-store/entries/{id}", get(entry)).route("/api/stores", get(stores)).route("/api/schema", get(schema)).route("/api/records", get(records))
        .with_state(fixture).merge(assets)
        .layer(axum::middleware::from_fn(|headers: HeaderMap, req: axum::extract::Request, next: axum::middleware::Next| async move {
            if headers.get("host").and_then(|h| h.to_str().ok()) != Some(ADDRESS) {
                return Err(StatusCode::BAD_REQUEST);
            }
            Ok(next.run(req).await)
        }));
    let url = format!("http://{ADDRESS}/");
    println!("IC DB Explorer  {url}");
    let mut desktop = None;
    match mode {
        "browser" => {
            let opener = if cfg!(target_os = "macos") {
                "open"
            } else {
                "xdg-open"
            };
            if let Err(error) = std::process::Command::new(opener).arg(&url).spawn() {
                eprintln!("Could not launch the browser ({error}). Open {url}");
            }
        }
        "desktop" => {
            desktop = Some(
                tokio::process::Command::new(
                    "crates/ic-db-explorer/src-tauri/target/debug/ic-db-explorer-desktop",
                )
                .kill_on_drop(true)
                .spawn()?,
            )
        }
        "serve" => (),
        _ => return Err("expected browser, desktop or serve".into()),
    }
    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            if let Some(mut child) = desktop {
                tokio::select! { _ = shutdown() => {}, _ = child.wait() => {} }
            } else {
                shutdown().await
            }
        })
        .await?;
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "browser".into());
    let wasm = match std::env::var_os("IC_DB_EXPLORER_WASM") {
        Some(path) => std::fs::read(path)?,
        None => include_bytes!("../bundle/fixture.wasm").to_vec(),
    };
    let listener = tokio::net::TcpListener::bind(ADDRESS).await?;
    let pic = Arc::new(ic_db_cli::host::instance().await?);
    let canister = pic.create_canister().await;
    pic.add_cycles(canister, 2_000_000_000_000).await;
    pic.install_canister(canister, wasm, vec![], None).await;
    let result = serve(
        listener,
        Fixture {
            pic: pic.clone(),
            canister,
        },
        &mode,
    )
    .await;
    Arc::into_inner(pic)
        .ok_or("fixture still in use")?
        .drop()
        .await;
    result
}
