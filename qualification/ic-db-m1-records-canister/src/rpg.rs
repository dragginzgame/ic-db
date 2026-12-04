//! Independent RPG database for the local Explorer.
use crate::{Backing, Database, MemoryRuntime, StableKey, console, runtime, transport};
use ic_db::{Batch, Store};
use ic_db_cli::fixture_codec::method;
use rpg_schema::{Character, Grid, RpgStore, Visit};
use transport::{ConsolePage, SchemaResponse, Status};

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
    let status = Status {
        schema: db.schema().fingerprint(),
        incarnation: db.incarnation(),
        revision: db.revision::<Character>().unwrap(),
        pages: ic_storage::Memory::size(&ic_storage::DefaultMemoryImpl::default()),
    };
    crate::describe(&db, None, status)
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
        ($entity:ident, $row:ident, $($column:ident => $value:expr),+ $(,)?) => {{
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
            Ok(console::display(page, &[$(stringify!($column)),+], |$row| vec![$($value),+]))
        }};
    }
    let field = filter.as_ref().map(|(name, _)| name.as_str());
    match (entity.as_str(), field) {
        ("Character", None | Some("id" | "name" | "class_name")) => page!(Character, r,
            name => r.name.to_string(),
            class_name => r.class_name.to_string(),
            level => r.level.to_string(),
            id => r.id.to_string(),
            description => r.description.to_string(),
            background => r.background.to_string(),
            homeland => r.homeland.to_string(),
            experience => r.experience.to_string(),
            renown => r.renown.to_string(),
            strength => r.strength.to_string(),
            dexterity => r.dexterity.to_string(),
            constitution => r.constitution.to_string(),
            intelligence => r.intelligence.to_string(),
            wisdom => r.wisdom.to_string(),
            charisma => r.charisma.to_string(),
            hit_points => r.hit_points.to_string(),
            armor_class => r.armor_class.to_string(),
            spell_slots => r.spell_slots.to_string(),
            initiative_bonus => r.initiative_bonus.to_string(),
            gold_pieces => r.gold_pieces.to_string(),
            critical_chance => r.critical_chance.to_string(),
            dodge_chance => r.dodge_chance.to_string(),
            is_npc => r.is_npc.to_string(),
            guild_rank => r.guild_rank.unwrap_or_else(|| "—".into()),
            mentor => format!("{} · level {} · {}", r.mentor.name, r.mentor.level, r.mentor.pid),
            resistances => r.resistances.join(", "),
            inventory_weights => format!("{:?}", r.inventory_weights),
            portrait => console::hex(&r.portrait),
            last_rest_at => r.last_rest_at.to_string(),
            respawn_cooldown => r.respawn_cooldown.as_millis().to_string(),
            created_at => r.created_at.to_string(),
            updated_at => r.updated_at.to_string(),
        ),
        ("Grid", None | Some("id" | "terrain")) => page!(Grid, r,
            id => r.id.to_string(),
            x => r.x.to_string(),
            y => r.y.to_string(),
            terrain => r.terrain.to_string(),
            elevation => r.elevation.to_string(),
            danger_level => r.danger_level.to_string(),
            discovered => r.discovered.to_string(),
            created_at => r.created_at.to_string(),
            updated_at => r.updated_at.to_string(),
        ),
        ("Visit", None | Some("id")) => {
            page!(Visit, r, id => r.id.to_string(), grid_id => r.grid_id.to_string())
        }
        ("Character" | "Grid" | "Visit", _) => Err("Unsupported RPG filter field".into()),
        _ => Err(format!("Unknown RPG entity {entity}")),
    }
}
