//! Schema-only Explorer for host-side application examples.
#![forbid(unsafe_code)]

use ic_db_cli::inspection;
mod server;

use axum::{
    Json, Router,
    extract::{Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
};
use ic_db::CompiledStore;
use ic_db_cli as transport;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, error::Error, sync::Arc};
use transport::{EntityView, TypeView};

#[derive(Serialize)]
struct StoreSchema {
    schema_fingerprint: String,
    entities: Vec<EntityView>,
    types: Vec<TypeView>,
}

type Stores = BTreeMap<String, StoreSchema>;

fn catalog(canisters: &[(&str, &[CompiledStore])]) -> Result<Stores, Box<dyn Error>> {
    let mut stores = Stores::new();
    for &(name, roster) in canisters {
        if name.is_empty() || name.contains('/') {
            return Err("expected a nonempty canister label without '/'".into());
        }
        for store in roster {
            let schema = (store.schema)();
            let description = schema.describe(None)?;
            let view = StoreSchema {
                schema_fingerprint: transport::lowercase_hex(&description.fingerprint, ""),
                entities: description
                    .entities
                    .iter()
                    .enumerate()
                    .map(|(index, entity)| {
                        let fields = store.field_order[index]
                            .iter()
                            .map(|&slot| &entity.fields[usize::from(slot)]);
                        inspection::entity_view(&schema, entity, fields)
                    })
                    .collect(),
                types: description
                    .types
                    .into_iter()
                    .map(inspection::named_type_view)
                    .collect(),
            };
            let key = format!("{name}/{}", store.key);
            if stores.insert(key.clone(), view).is_some() {
                return Err(format!("duplicate store {key}").into());
            }
        }
    }
    if stores.is_empty() {
        return Err("no compiled stores supplied".into());
    }
    Ok(stores)
}

#[derive(Deserialize)]
struct StoreRequest {
    store: String,
}

async fn schema(
    State(stores): State<Arc<Stores>>,
    Query(request): Query<StoreRequest>,
) -> Result<Response, StatusCode> {
    let store = stores.get(&request.store).ok_or(StatusCode::NOT_FOUND)?;
    #[derive(Serialize)]
    struct Reply<'a> {
        schema_only: bool,
        #[serde(flatten)]
        store: &'a StoreSchema,
    }
    Ok(Json(Reply {
        schema_only: true,
        store,
    })
    .into_response())
}

#[derive(clap::Parser)]
#[command(about = "Browse or export the compiled store schemas")]
struct CatalogArgs {
    /// Serve the catalog without opening a browser.
    #[arg(long, conflicts_with = "json")]
    no_open: bool,
    /// Write the schema catalog to standard output.
    #[arg(long)]
    json: bool,
}

/// Run a host example with each canister label paired with its `CompiledCanister::STORES`.
/// Opens a browser by default. `--no-open` prints the URL; `--json` exports the catalog.
/// # Errors
/// Returns invalid roster, command-line, serialization or local server errors.
pub fn show(canisters: &[(&str, &[CompiledStore])]) -> Result<(), Box<dyn Error>> {
    let args = match <CatalogArgs as clap::Parser>::try_parse() {
        Ok(args) => args,
        Err(help) if !help.use_stderr() => {
            help.print()?;
            return Ok(());
        }
        Err(error) => return Err(error.into()),
    };
    let stores = catalog(canisters)?;
    if args.json {
        #[derive(Serialize)]
        struct Catalog {
            version: u32,
            stores: Stores,
        }
        serde_json::to_writer_pretty(std::io::stdout().lock(), &Catalog { version: 1, stores })?;
        println!();
        return Ok(());
    }
    let mode = if args.no_open {
        server::Mode::Serve
    } else {
        server::Mode::Browser
    };
    tokio::runtime::Runtime::new()?.block_on(async {
        let routes = Router::new()
            .route(
                "/api/stores",
                get(|State(stores): State<Arc<Stores>>| async move {
                    Json(stores.keys().cloned().collect::<Vec<_>>())
                }),
            )
            .route("/api/schema", get(schema))
            .with_state(Arc::new(stores));
        server::serve(
            tokio::net::TcpListener::bind("127.0.0.1:0").await?,
            routes,
            mode,
        )
        .await
    })
}
