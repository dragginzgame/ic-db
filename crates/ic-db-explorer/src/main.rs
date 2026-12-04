//! Read-only HTTP view of one command-scoped IC DB qualification fixture.
use ic_db_cli::fixture_codec::method;
use ic_db_cli::relations;
mod server;
use axum::{
    Json, Router,
    extract::{Query, State},
    http::StatusCode,
    routing::get,
};
use ic_db_cli::{
    ConsolePage, SchemaResponse,
    fixture_codec::{self, Direction, MAX_BYTES},
};
use ic_testkit::pocket_ic::{CanisterId, nonblocking::PocketIc};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::sync::Arc;

type Failure = (StatusCode, String);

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
        Store::RecordsStore => {
            fixture
                .read("schema", method::SCHEMA, &None::<String>)
                .await
        }
        Store::RpgStore => fixture.read("rpg_schema", method::RPG_SCHEMA, &()).await,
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
            ic_db_cli::decode_hex(hex, ic_db::QueryCursor::MAX_ENCODED_BYTES)
                .filter(|bytes| !bytes.is_empty())
                .ok_or_else(|| (StatusCode::BAD_REQUEST, "Invalid cursor".into()))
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
        .read::<Result<_, String>>("explorer_documents", method::EXPLORER_DOCUMENTS, &query)
        .await?
        .map(Json)
        .map_err(|e| (StatusCode::UNPROCESSABLE_ENTITY, e))
}

async fn entry(
    State(fixture): State<Fixture>,
    axum::extract::Path(id): axum::extract::Path<u64>,
) -> Result<Json<relations::EntryRow>, Failure> {
    fixture
        .read::<Result<Option<_>, String>>("explorer_entry", method::EXPLORER_ENTRY, &id)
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
                .read::<Result<ConsolePage, String>>(
                    "browse",
                    method::BROWSE,
                    &(page.entity, cursor),
                )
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
                .read(
                    "rpg_browse",
                    method::RPG_BROWSE,
                    &(page.entity, cursor, filter),
                )
                .await?
        }
    }
    .map(Json)
    .map_err(|e| (StatusCode::UNPROCESSABLE_ENTITY, e))
}

async fn browse_data(
    State(fixture): State<Fixture>,
    Json(request): Json<ic_db_cli::browse::Request>,
) -> Result<Json<ic_db_cli::browse::Page>, Failure> {
    fixture
        .read::<Result<_, String>>("explorer_data", method::EXPLORER_DATA, &request)
        .await?
        .map(Json)
        .map_err(|e| (StatusCode::UNPROCESSABLE_ENTITY, e))
}

fn fixture_routes(fixture: Fixture) -> Router {
    Router::new()
        .route("/api/records-store/documents", get(documents))
        .route("/api/records-store/entries/{id}", get(entry))
        .route("/api/stores", get(stores))
        .route("/api/schema", get(schema))
        .route("/api/records", get(records))
        .route("/api/browse", axum::routing::post(browse_data))
        .with_state(fixture)
}

#[derive(clap::Parser)]
#[command(about = "Browse the local IC DB fixture")]
struct Args {
    #[arg(value_enum, default_value = "browser")]
    mode: server::Mode,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mode = <Args as clap::Parser>::parse().mode;
    let wasm = match std::env::var_os("IC_DB_EXPLORER_WASM") {
        Some(path) => std::fs::read(path)?,
        None => include_bytes!("../bundle/fixture.wasm").to_vec(),
    };
    let port =
        std::env::var("IC_DB_EXPLORER_PORT").map_or(Ok(4175), |value| value.parse::<u16>())?;
    let listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port)).await?;
    let pic = Arc::new(ic_db_cli::host::instance().await?);
    let canister = pic.create_canister().await;
    pic.add_cycles(canister, 2_000_000_000_000).await;
    pic.install_canister(canister, wasm, vec![], None).await;
    let result = server::serve(
        listener,
        fixture_routes(Fixture {
            pic: pic.clone(),
            canister,
        }),
        mode,
    )
    .await;
    Arc::into_inner(pic)
        .ok_or("fixture still in use")?
        .drop()
        .await;
    result
}
