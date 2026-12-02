#[test]
fn fixture_initialization_and_category_query_run_without_ic_calls() {
    super::initialize(());
    assert_eq!(super::category(1), [(1, 11), (3, 31), (5, 51)]);
}

#[test]
fn envelope_batch_can_be_exercised_without_a_meter() {
    use super::{Database, KEY, RecordsStore, StableKey};
    let memory = super::runtime()
        .open_memory(&StableKey::parse(KEY).unwrap())
        .unwrap();
    drop(Database::create(memory, RecordsStore::compiled(), [1; 16]).unwrap());
    super::envelope::write(0, 2, 0, false, 48).unwrap();
    let host = super::runtime();
    let db = super::open(&host);
    assert_eq!(db.cardinality::<super::schema::EnvelopeRow>().unwrap(), 2);
    let row = db.get::<super::schema::EnvelopeRow>(2).unwrap().unwrap();
    assert_eq!(row.a.as_bytes(), &[0; 48]);
}

#[test]
fn inspection_exposes_the_embedded_source_and_named_lookup() {
    use super::schema::{Entry, RecordsStore};
    use ic_db::design::prelude::*;
    #[record(fields(field(name = "entry", value(item(prim = "Nat64")))))]
    struct Details {}
    #[entity(store=RecordsStore, pk(field="id"),index(name="lookup",field="details.entry"),
        fields(field(name="id",value(item(prim="Nat64"))),
            field(name="details",value(item(is="Details")),references(entity="Entry",member="entry"))))]
    struct Owner {}
    let schema = Schema::new(&[Entry::SCHEMA, Owner::SCHEMA]).unwrap();
    let view = super::inspection::entity_view(&schema, Owner::SCHEMA, Owner::SCHEMA.fields.iter());
    let field = view.fields.iter().find(|f| f.name == "details").unwrap();
    let relation = field.reference.as_ref().unwrap();
    assert_eq!(relation.member.as_deref(), Some("entry"));
    assert_eq!(relation.target_entity, "Entry");
    assert_eq!(relation.target_field, "id");
    assert_eq!(relation.index.as_deref(), Some("lookup"));
    let row = Owner::insert().id(1).details(Details { entry: 2 });
    let _ = ic_db::Batch::new().insert_input(row).unwrap();
}

#[test]
fn inspection_preserves_compound_identity_order_and_reference_target() {
    use super::schema::{Entry, RecordsStore};
    use ic_db::design::prelude::*;

    #[entity(store=RecordsStore, pk(fields=["wallet","project"]), index(field="wallet"),
        fields(field(name="project",value(item(prim="Nat32"))),
               field(name="wallet",value(item(prim="Nat64")),references(entity="Entry"))))]
    struct Membership {}
    #[entity(store=RecordsStore, pk(field="id"), index(fields=["owner","project"],references(entity="Membership")),
        fields(field(name="id",value(item(prim="Nat8"))),field(name="owner",value(item(prim="Nat64"))),
               field(name="project",value(item(prim="Nat32")))))]
    struct Receipt {}
    let schema = Schema::new(&[Entry::SCHEMA, Membership::SCHEMA, Receipt::SCHEMA]).unwrap();
    let inspect = |entity: &ic_db::EntitySchema| {
        super::inspection::entity_view(&schema, entity, entity.fields.iter())
    };
    let membership = inspect(Membership::SCHEMA);
    assert_eq!(membership.primary, ["wallet", "project"]);
    assert_eq!(membership.indexes[0].name, "wallet");
    let wallet = membership
        .fields
        .iter()
        .find(|field| field.name == "wallet")
        .unwrap();
    let relation = wallet.reference.as_ref().unwrap();
    assert_eq!(relation.target_entity, "Entry");
    assert_eq!(relation.target_field, "id");
    assert_eq!(
        relation.index.as_deref(),
        Some("Primary key (wallet, project)")
    );
    let view = inspect(Receipt::SCHEMA);
    assert_eq!(view.indexes[0].reference.as_deref(), Some("Membership"));
    assert_eq!(view.indexes[0].fields, ["owner", "project"]);
}
