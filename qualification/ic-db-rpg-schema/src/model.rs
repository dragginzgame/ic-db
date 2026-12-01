//! Local schema for the imported RPG fixture.
use ic_db::design::prelude::*;

/// Logical owner of the RPG store.
#[canister]
pub struct RpgCanister {}

/// Independent RPG database.
#[store(canister = RpgCanister, key = "m1.rpg.v1")]
pub struct RpgStore {}

/// A character’s embedded mentor profile.
#[record(fields(
    field(name = "name", value(item(prim = "Text", max_bytes = 64))),
    field(name = "level", value(item(prim = "Nat16"))),
    field(name = "pid", value(item(prim = "Principal")))
))]
pub struct CharacterMentor {}

/// Imported RPG character, statistics and inventory.
#[entity(store = RpgStore,
    pk(field = "id"),
    index(field = "name"),
    index(field = "class_name"),
    index(fields = ["level", "class_name"]),
    fields(
        field(name = "id",
            value(item(prim = "Ulid"))
        ),
        field(name = "name", value(item(prim = "Text", max_bytes = 64))),
        field(name = "description", value(item(prim = "Text", max_bytes = 512))),
        field(name = "class_name", value(item(prim = "Text", max_bytes = 64))),
        field(name = "background", value(item(prim = "Text", max_bytes = 64))),
        field(name = "homeland", value(item(prim = "Text", max_bytes = 64))),
        field(name = "level", value(item(prim = "Nat16"))),
        field(name = "experience", value(item(prim = "Nat64"))),
        field(name = "renown", value(item(prim = "Int16"))),
        field(name = "strength", value(item(prim = "Int16"))),
        field(name = "dexterity", value(item(prim = "Int16"))),
        field(name = "constitution", value(item(prim = "Int16"))),
        field(name = "intelligence", value(item(prim = "Int16"))),
        field(name = "wisdom", value(item(prim = "Int16"))),
        field(name = "charisma", value(item(prim = "Int16"))),
        field(name = "hit_points", value(item(prim = "Int32"))),
        field(name = "armor_class", value(item(prim = "Nat8"))),
        field(name = "spell_slots", value(item(prim = "Nat8"))),
        field(name = "initiative_bonus", value(item(prim = "Int8"))),
        field(name = "gold_pieces", value(item(prim = "Nat32"))),
        field(name = "critical_chance", value(item(prim = "Decimal", scale = 2))),
        field(name = "dodge_chance", value(item(prim = "Float64"))),
        field(name = "is_npc", value(item(prim = "Bool"))),
        field(name = "guild_rank", value(opt, item(prim = "Text", max_bytes = 64))),
        field(name = "mentor", value(item(is = "CharacterMentor"))),
        field(name = "resistances", value(many, max_items = 8, item(prim = "Text", max_bytes = 64))),
        field(name = "inventory_weights", value(many, max_items = 8, item(prim = "Nat16"))),
        field(name = "portrait", value(item(prim = "Blob", max_bytes = 64))),
        field(name = "last_rest_at", value(item(prim = "Timestamp"))),
        field(name = "respawn_cooldown", value(item(prim = "Duration"))),
        field(name = "created_at", value(item(prim = "Timestamp"))),
        field(name = "updated_at", value(item(prim = "Timestamp")))
    )
)]
pub struct Character {}

/// Map cell identified by its packed coordinates.
#[entity(store = RpgStore,
    pk(field = "id"),
    index(fields = ["terrain"]),
    index(fields = ["danger_level", "terrain"]),
    fields(
        field(name = "id", value(item(prim = "Nat32"))),
        field(name = "x", value(item(prim = "Nat16"))),
        field(name = "y", value(item(prim = "Nat16"))),
        field(name = "terrain", value(item(prim = "Text", max_bytes = 64))),
        field(name = "elevation", value(item(prim = "Int16"))),
        field(name = "danger_level", value(item(prim = "Nat8"))),
        field(name = "discovered", value(item(prim = "Bool"))),
        field(name = "created_at", value(item(prim = "Timestamp"))),
        field(name = "updated_at", value(item(prim = "Timestamp")))
    )
)]
pub struct Grid {}

/// Historical visit to a map cell, including cells retired from the map.
#[entity(
    store = RpgStore,
    pk(field = "id"),
    fields(
        field(name = "id", value(item(prim = "Nat32"))),
        field(name = "grid_id", value(item(prim = "Nat32")), references(entity = "Grid", weak))
    )
)]
pub struct Visit {}
