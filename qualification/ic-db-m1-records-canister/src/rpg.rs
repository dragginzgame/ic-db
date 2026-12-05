//! Independent RPG database for the local Explorer.
use crate::{Backing, Database, MemoryRuntime, StableKey, console, runtime, transport};
use ic_db::{Batch, Store};
use ic_db_cli::fixture_codec::method;
use rpg_schema::{Character, Grid, RpgStore, Visit};
use transport::{ConsolePage, SchemaResponse};

pub(super) const KEY: &str = RpgStore::KEY;

fn memory(host: &MemoryRuntime<Backing>) -> ic_storage::RuntimeMemory<Backing> {
    host.open_memory(&StableKey::parse(KEY).unwrap()).unwrap()
}

pub(super) fn initialize(host: &MemoryRuntime<Backing>) {
    let mut db = Database::create(memory(host), RpgStore::compiled(), [2; 16]).unwrap();
    seed(&mut db, &rpg_schema::characters());
    let mut cells = rpg_schema::grid();
    seed(&mut db, &cells);
    let live = cells[0].id;
    let mut retired = cells.pop().unwrap();
    retired.id = u32::MAX;
    seed(&mut db, std::slice::from_ref(&retired));
    let mut batch = Batch::new();
    batch
        .insert(&Visit {
            id: 1,
            grid_id: live,
        })
        .unwrap();
    batch.delete::<Grid>(retired.id).unwrap();
    batch
        .insert(&Visit {
            id: 2,
            grid_id: retired.id,
        })
        .unwrap();
    db.commit(batch).unwrap();
}

fn seed<E: ic_db::Entity>(db: &mut Database, rows: &[E]) {
    for chunk in rows.chunks(8) {
        let mut batch = Batch::new();
        for row in chunk {
            batch.insert(row).unwrap();
        }
        db.commit(batch).unwrap();
    }
}

pub(super) fn open() -> Database {
    Database::open(memory(&runtime()), RpgStore::compiled()).unwrap()
}

// rpg_schema
// Read the local RPG fixture.
// guard  : validates the private fixture request frame.
// limits : 64 KiB request and reply.
#[ic_platform_runtime::query(
    runtime = ic_platform_runtime, name = "rpg_schema",
    guard = crate::transport::admit::<{ method::RPG_SCHEMA }>,
    decode = crate::transport::decode::<_, { method::RPG_SCHEMA }>,
    encode = crate::transport::encode::<_, { method::RPG_SCHEMA }>,
    max_bytes = 65_536, on_error = crate::transport::endpoint_error
)]
fn rpg_schema((): ()) -> SchemaResponse {
    let db = open();
    crate::describe(&db, None, crate::status::<Character>(&db))
}

// rpg_browse
// Read the local RPG fixture.
// guard  : validates the private fixture request frame.
// limits : 64 KiB request and reply.
#[ic_platform_runtime::query(
    runtime = ic_platform_runtime, name = "rpg_browse",
    guard = crate::transport::admit::<{ method::RPG_BROWSE }>,
    decode = crate::transport::decode::<_, { method::RPG_BROWSE }>,
    encode = crate::transport::encode::<_, { method::RPG_BROWSE }>,
    max_bytes = 65_536, on_error = crate::transport::endpoint_error
)]
fn rpg_browse(
    (entity, after, filter): (String, Option<Vec<u8>>, Option<(String, String)>),
) -> Result<ConsolePage, String> {
    let db = open();
    let cursor = crate::queries::decode_cursor(after.as_deref()).map_err(console::message)?;
    macro_rules! page {
        (@cell $row:ident, $column:ident) => { $row.$column.to_string() };
        (@cell $row:ident, $column:ident => $value:expr) => { $value };
        ($entity:ident, $row:ident, $($column:ident $(=> $value:expr)?),+ $(,)?) => {{
            let mut query = db.query::<$entity>().limit(12).work_limit(64).after(cursor.as_ref());
            if let Some((field, value)) = &filter {
                query = if field == "id" {
                    let key = value.parse::<<$entity as ic_db::Entity>::Key>().map_err(|_| "Invalid primary key")?;
                    query.eq(field, key)
                } else {
                    query.eq(field, value.as_str())
                };
            }
            let page = query.fetch().map_err(console::message)?;
            Ok(console::display(page, &[$(stringify!($column)),+], |$row| vec![$(page!(@cell $row, $column $(=> $value)?)),+]))
        }};
    }
    let field = filter.as_ref().map(|(name, _)| name.as_str());
    match (entity.as_str(), field) {
        ("Character", None | Some("id" | "name" | "class_name")) => page!(Character, r,
            name, class_name, level, id, description, background, homeland, experience, renown,
            strength, dexterity, constitution, intelligence, wisdom, charisma, hit_points,
            armor_class, spell_slots, initiative_bonus, gold_pieces, critical_chance, dodge_chance, is_npc,
            guild_rank => r.guild_rank.unwrap_or_else(|| "—".into()),
            mentor => format!("{} · level {} · {}", r.mentor.name, r.mentor.level, r.mentor.pid),
            resistances => r.resistances.join(", "),
            inventory_weights => format!("{:?}", r.inventory_weights),
            portrait => console::hex(&r.portrait),
            last_rest_at,
            respawn_cooldown => r.respawn_cooldown.as_millis().to_string(),
            created_at, updated_at,
        ),
        ("Grid", None | Some("id" | "terrain")) => page!(
            Grid,
            r,
            id,
            x,
            y,
            terrain,
            elevation,
            danger_level,
            discovered,
            created_at,
            updated_at,
        ),
        ("Visit", None | Some("id")) => {
            page!(Visit, r, id, grid_id)
        }
        ("Character" | "Grid" | "Visit", _) => Err("Unsupported RPG filter field".into()),
        _ => Err(format!("Unknown RPG entity {entity}")),
    }
}
