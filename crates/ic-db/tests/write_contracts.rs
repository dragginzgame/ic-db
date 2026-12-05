//! Write contracts at the schema and storage boundaries.

pub mod support;
use ic_db::testing::raw_map;

use ic_db::design::prelude::*;
use ic_db::{
    Batch, DatabaseSession, Error,
    testing::{Fixture, FixtureStore},
};

/// A thumbnail with an explicit encoded-row budget.
#[entity(
    store = FixtureStore,
    pk(field = "id"),
    max_row_bytes = "128 KiB",
    fields(
        field(name = "id", value(item(prim = "Nat64"))),
        field(name = "payload", value(item(prim = "Blob", max_bytes = "128 KiB")))
    ),
    timestamps
)]
struct Thumbnail {}

/// A bounded list of references to thumbnails, with repeated references permitted.
#[entity(
    store = FixtureStore,
    pk(field = "id"),
    fields(
        field(name = "id", value(item(prim = "Nat64"))),
        field(name = "images", value(opt, many, max_items = 4, item(prim = "Nat64")), references(entity = "Thumbnail"))
    )
)]
struct Gallery {}

#[test]
fn describe_reports_reference_targets_independently_of_live_counts() {
    let schema = Schema::new(&[Gallery::SCHEMA, Thumbnail::SCHEMA]).unwrap();
    let describe = || serde_json::to_value(schema.describe(Some("Gallery")).unwrap()).unwrap();
    let before = describe();
    let images = &before["entities"][0]["fields"][1];
    assert_eq!(images["reference"]["entity_name"], "Thumbnail");
    assert_eq!(images["optional"], true);
    assert_eq!(images["value"]["List"]["max_items"], 4);
    let fixture = Fixture::new("media.data.v1");
    let mut db = fixture.create(schema.clone(), [1; 16]).unwrap();
    assert_eq!(db.cardinality_by_name("Gallery").unwrap(), 0);
    let mut batch = Batch::new();
    batch
        .insert(&Gallery {
            id: 1,
            images: None,
        })
        .unwrap();
    db.commit(batch).unwrap();
    assert_eq!(db.cardinality_by_name("Gallery").unwrap(), 1);
    assert_eq!(describe(), before);
}

#[test]
fn list_references_follow_final_batch_state_and_large_rows_reopen() {
    let fixture = Fixture::new("media.data.v1");
    let schema = Schema::new(&[Gallery::SCHEMA, Thumbnail::SCHEMA]).unwrap();
    let session = DatabaseSession::new(fixture.create(schema.clone(), [1; 16]).unwrap());
    let mut batch = Batch::at_for_test(Timestamp::from_millis(100));
    let gallery = Gallery {
        id: 2,
        images: Some(vec![1, 1]),
    };
    batch.insert(&gallery).unwrap();
    let photo = batch
        .insert_input(Thumbnail::insert().id(1).payload(vec![7; 30_000]))
        .unwrap();
    session.commit(batch).unwrap();
    drop(session);
    let session = DatabaseSession::new(fixture.open(schema).unwrap());
    assert_eq!(session.get(photo.id()).unwrap(), Some(photo.clone()));
    assert!(matches!(
        session.delete(photo.id()),
        Err(Error::ReferenceViolation)
    ));
    let mut updated = photo.clone();
    updated.payload.resize(131072 - 28, 3);
    let stored = session.replace(&updated).unwrap();
    assert_eq!(stored.encode().unwrap().len(), 131072);
    assert_eq!(stored.created_at, photo.created_at);
    assert!(stored.updated_at > photo.updated_at);
    assert_eq!(session.get(stored.id()).unwrap(), Some(stored.clone()));
    assert_eq!(session.replace(&stored).unwrap(), stored);
    updated = stored;
    updated.payload.push(0);
    assert!(matches!(session.replace(&updated), Err(Error::Limit)));
    let invalid = Gallery {
        images: Some(vec![9]),
        ..gallery.clone()
    };
    assert!(matches!(
        session.replace(&invalid),
        Err(Error::ReferenceViolation)
    ));
    assert_eq!(session.get(gallery.id()).unwrap(), Some(gallery.clone()));
    let mut batch = Batch::new();
    batch.delete(photo.id()).unwrap();
    batch
        .replace(&Gallery {
            images: None,
            ..gallery
        })
        .unwrap();
    session.commit(batch).unwrap();
    let revision = session.read().unwrap().revision::<Thumbnail>().unwrap();
    session.delete(photo.id()).unwrap();
    assert_eq!(
        session.read().unwrap().revision::<Thumbnail>().unwrap(),
        revision
    );
}

#[test]
fn list_entry_validation_checks_membership_owner_suffix_and_other_index_bounds() {
    use ic_db::Database;
    use ic_storage::{StableKey, VectorMemory};

    #[entity(store = FixtureStore, pk(field = "id"), index(field = "label"), fields(
        field(name = "id", value(item(prim = "Nat64"))),
        field(name = "label", value(item(prim = "Text", max_bytes = 512))),
        field(name = "images", value(many, max_items = 4, item(prim = "Nat64")), references(entity = "Thumbnail"))
    ))]
    struct Album {}

    let backing = VectorMemory::default();
    let runtime = crate::support::host(backing.clone());
    let slot = StableKey::parse("test.db.v1").unwrap();
    let allocation = || runtime.open_memory(&slot).unwrap();
    let schema = Schema::new(&[Album::SCHEMA, Thumbnail::SCHEMA]).unwrap();
    let mut db = Database::create(allocation(), schema.clone(), [1; 16]).unwrap();
    let mut seed = Batch::at_for_test(Timestamp::from_millis(1));
    for id in [1, 2] {
        seed.insert_input(Thumbnail::insert().id(id).payload(vec![]))
            .unwrap();
    }
    let mut album = Album {
        id: 9,
        label: String::new(),
        images: vec![1, 1],
    };
    seed.insert(&album).unwrap();
    db.commit(seed).unwrap();
    drop(db);

    let raw = raw_map::RawMap::load(allocation());
    let original = raw.keys().find(|key| key.first() == Some(&4)).unwrap();
    let owner = raw.get(&original).unwrap();
    drop(raw);
    // Raw Nat64 target and owner follow the tag, entity and field identifiers.
    for (target, suffix) in [(2_u64, 9_u64), (1, 8)] {
        let mut forged = original[..9].to_vec();
        forged.extend(target.to_be_bytes());
        forged.extend(suffix.to_be_bytes());
        let mut raw = raw_map::RawMap::load(allocation());
        raw.insert(forged.clone(), owner.clone());
        drop(raw);
        let mut db = Database::open(allocation(), schema.clone()).unwrap();
        let before = backing.borrow().clone();
        let mut delete = Batch::new();
        delete.delete::<Thumbnail>(target).unwrap();
        assert!(matches!(db.commit(delete), Err(Error::Corrupt)));
        assert_eq!(*backing.borrow(), before);
        drop(db);
        raw_map::RawMap::load(allocation()).remove(&forged);
    }
    // The stored row fits, but its unrelated secondary key exceeds 512 bytes.
    let mut row_key = vec![2];
    row_key.extend(Album::SCHEMA.id.to_be_bytes());
    row_key.extend(album.id.to_be_bytes());
    album.label = "x".repeat(512);
    let saved = raw_map::RawMap::load(allocation())
        .insert(row_key.clone(), album.encode().unwrap())
        .unwrap();
    let mut db = Database::open(allocation(), schema.clone()).unwrap();
    let before = backing.borrow().clone();
    let mut delete = Batch::new();
    delete.delete::<Thumbnail>(1).unwrap();
    assert!(matches!(db.commit(delete), Err(Error::Limit)));
    assert_eq!(*backing.borrow(), before);
    drop(db);
    // An ordinary secondary scan still validates list framing in the fetched owner.
    // Canonical field order places the list count immediately after the Nat64 ID.
    let mut invalid_count = saved.clone();
    invalid_count[8..12].copy_from_slice(&5_u32.to_le_bytes());
    raw_map::RawMap::load(allocation()).insert(row_key.clone(), invalid_count);
    let db = Database::open(allocation(), schema.clone()).unwrap();
    let before = backing.borrow().clone();
    assert!(matches!(
        db.query::<Album>()
            .order_by(&[Album::LABEL])
            .select(|row| row.id)
            .fetch(),
        Err(Error::Corrupt)
    ));
    assert_eq!(*backing.borrow(), before);
    drop(db);
    raw_map::RawMap::load(allocation()).insert(row_key, saved);
    let mut db = Database::open(allocation(), schema).unwrap();
    let page = db
        .query::<Album>()
        .order_by(&[Album::LABEL])
        .select(|row| row.id)
        .fetch()
        .unwrap();
    assert_eq!(page.rows, [album.id]);
    assert_eq!(page.fetched, 1);
    let mut delete = Batch::new();
    delete.delete::<Thumbnail>(2).unwrap();
    db.commit(delete).unwrap();
}

#[test]
fn upsert_repoints_references_using_the_final_batch_state() {
    let schema = Schema::new(&[Gallery::SCHEMA, Thumbnail::SCHEMA]).unwrap();
    let fixture = Fixture::new("media.data.v1");
    let mut db = fixture.create(schema.clone(), [1; 16]).unwrap();
    let mut gallery = Gallery {
        id: 9,
        images: Some(vec![1]),
    };
    let mut batch = Batch::new();
    batch.upsert(&gallery).unwrap();
    let first = batch
        .insert_input(Thumbnail::insert().id(1).payload(vec![1]))
        .unwrap();
    assert_eq!(db.commit_returning(batch, gallery.id()).unwrap(), gallery);

    gallery.images = Some(vec![2]);
    let mut batch = Batch::new();
    batch.delete(first.id()).unwrap();
    batch.upsert(&gallery).unwrap();
    assert!(matches!(db.commit(batch), Err(Error::ReferenceViolation)));
    assert_eq!(db.get::<Gallery>(9).unwrap().unwrap().images, Some(vec![1]));
    assert_eq!(db.get(first.id()).unwrap(), Some(first.clone()));

    let mut batch = Batch::new();
    batch.delete(first.id()).unwrap();
    batch.upsert(&gallery).unwrap();
    let second = batch
        .insert_input(Thumbnail::insert().id(2).payload(vec![2]))
        .unwrap();
    assert_eq!(db.commit_returning(batch, gallery.id()).unwrap(), gallery);
    drop(db);
    let mut db = fixture.open(schema).unwrap();
    assert_eq!(db.get(gallery.id()).unwrap(), Some(gallery));
    assert_eq!(db.get(first.id()).unwrap(), None);
    assert_eq!(db.get(second.id()).unwrap(), Some(second.clone()));
    let mut batch = Batch::new();
    batch.delete(second.id()).unwrap();
    assert!(matches!(db.commit(batch), Err(Error::ReferenceViolation)));
}

macro_rules! wide {
    ($($field:tt),*) => {
        #[entity(store = FixtureStore, pk(field = "id"), fields(
            field(name = "id", value(item(prim = "Nat64"))),
            $(field(name = $field, value(item(prim = "Nat8")), default = 0),)*
            field(name = "z", value(item(prim = "Nat8")))
        ))]
        struct Wide {}
    }
}

wide!(
    "a01", "a02", "a03", "a04", "a05", "a06", "a07", "a08", "a09", "a10", "a11", "a12", "a13",
    "a14", "a15", "a16", "a17", "a18", "a19", "a20", "a21", "a22", "a23", "a24", "a25", "a26",
    "a27", "a28", "a29", "a30"
);

/// Projection of field 32 in canonical order.
#[record(fields(field(name = "z", value(item(prim = "Nat8")))))]
struct Last {}

#[test]
fn projection_and_replacement_use_the_highest_field_bit() {
    let db = Fixture::new("wide.rows.v1")
        .create(Schema::new(&[Wide::SCHEMA]).unwrap(), [1; 16])
        .unwrap();
    let session = DatabaseSession::new(db);
    let mut row = session.insert_input(Wide::insert().id(1).z(9)).unwrap();
    row.z = 12;
    session.replace(&row).unwrap();
    let page = session.query::<Wide>().select_as::<Last>().fetch().unwrap();
    assert_eq!(page.rows, vec![Last { z: 12 }]);
}

/// The compound unique index orders siblings within each parent's range.
#[entity(store = FixtureStore, pk(field = "id"),
    index(fields = ["thumbnail_id", "slot"], unique),
    fields(field(name = "id", value(item(prim = "Nat64"))),
           field(name = "thumbnail_id", value(item(prim = "Nat64")), references(entity = "Thumbnail")),
           field(name = "slot", value(item(prim = "Nat64")))))]
struct Tile {}

#[test]
fn indexed_delete_pages_prove_exhaustion_and_commit_final_parent_atomically() {
    for children in [0, 33, 100, 101] {
        let fixture = Fixture::new("media.data.v1");
        let mut db = fixture
            .create(
                Schema::new(&[Thumbnail::SCHEMA, Tile::SCHEMA, Gallery::SCHEMA]).unwrap(),
                [2; 16],
            )
            .unwrap();
        let mut seed = Batch::at_for_test(Timestamp::from_millis(100));
        for id in 1..=2 {
            seed.insert_input(Thumbnail::insert().id(id).payload(vec![]))
                .unwrap();
            for slot in 0..if id == 1 { children } else { 33 } {
                seed.insert(&Tile {
                    id: slot * 2 + id,
                    thumbnail_id: id,
                    slot,
                })
                .unwrap();
            }
        }
        seed.insert(&Gallery {
            id: 9,
            images: Some(vec![1]),
        })
        .unwrap();
        db.commit(seed).unwrap();
        let mut batch = Batch::new();
        let select = |db: &ic_db::Database, batch: &mut Batch| {
            db.stage_delete_page::<Tile>(batch, Tile::THUMBNAIL_ID, 1_u64, 100)
                .unwrap()
        };
        let page = select(&db, &mut batch);
        assert_eq!(page.staged, children.min(100) as usize);
        assert_eq!(page.exhausted, children <= 100);
        if !page.exhausted {
            db.commit(batch).unwrap();
            assert!(db.get::<Thumbnail>(1).unwrap().is_some());
            batch = Batch::new();
            let last = select(&db, &mut batch);
            assert!(last.exhausted);
            assert_eq!(last.staged, 1);
        }
        batch.delete::<Thumbnail>(1).unwrap();
        assert!(matches!(db.commit(batch), Err(Error::ReferenceViolation)));
        let mut retry = Batch::new();
        let last = select(&db, &mut retry);
        assert_eq!(
            last.staged,
            if children == 101 {
                1
            } else {
                children as usize
            }
        );
        assert!(last.exhausted);
        retry.delete::<Gallery>(9).unwrap();
        retry.delete::<Thumbnail>(1).unwrap();
        db.commit(retry).unwrap();
        assert!(db.get::<Thumbnail>(1).unwrap().is_none());
        assert_eq!(db.cardinality_by_name("Tile").unwrap(), 33);
        for slot in 0..33 {
            assert!(db.get::<Tile>(slot * 2 + 2).unwrap().is_some());
        }
    }
}

#[test]
fn delete_page_admission_errors_preserve_existing_batch() {
    let fixture = Fixture::new("media.data.v1");
    let mut db = fixture
        .create(
            Schema::new(&[Thumbnail::SCHEMA, Tile::SCHEMA]).unwrap(),
            [3; 16],
        )
        .unwrap();
    let mut seed = Batch::at_for_test(Timestamp::from_millis(100));
    seed.insert_input(Thumbnail::insert().id(1).payload(vec![]))
        .unwrap();
    for id in 1..=2 {
        seed.insert(&Tile {
            id,
            thumbnail_id: 1,
            slot: id,
        })
        .unwrap();
    }
    db.commit(seed).unwrap();
    let mut batch = Batch::new();
    for id in 10..(10 + Batch::MAX_MUTATIONS as u64 - 1) {
        batch.delete::<Tile>(id).unwrap();
    }
    assert!(matches!(
        db.stage_delete_page::<Tile>(&mut batch, Tile::SLOT, 1_u64, 100),
        Err(Error::InvalidQuery)
    ));
    assert!(matches!(
        db.stage_delete_page::<Tile>(&mut batch, Tile::THUMBNAIL_ID, 1_u64, 100),
        Err(Error::Limit)
    ));
    assert_eq!(batch.remaining_mutations(), 1);
    batch.delete::<Tile>(2).unwrap();
    db.commit(batch).unwrap();
    assert!(db.get::<Tile>(1).unwrap().is_some());
    assert!(db.get::<Tile>(2).unwrap().is_none());
}

#[test]
fn payload_refusal_preserves_the_remaining_mutation_slots() {
    let mut batch = Batch::at_for_test(Timestamp::from_millis(100));
    let thumbnail = |id| Thumbnail::insert().id(id).payload(vec![0; 64 * 1024]);
    batch.insert_input(thumbnail(1)).unwrap();
    assert!(matches!(
        batch.insert_input(thumbnail(2)),
        Err(Error::Limit)
    ));
    assert_eq!(batch.remaining_mutations(), Batch::MAX_MUTATIONS - 1);
    batch.delete::<Thumbnail>(3).unwrap();
    assert_eq!(batch.remaining_mutations(), Batch::MAX_MUTATIONS - 2);
}

#[test]
fn delete_page_accepts_the_full_mutation_budget() {
    let mut db = Fixture::new("media.data.v1")
        .create(
            Schema::new(&[Thumbnail::SCHEMA, Tile::SCHEMA]).unwrap(),
            [4; 16],
        )
        .unwrap();
    let mut parent = Batch::at_for_test(Timestamp::from_millis(100));
    parent
        .insert_input(Thumbnail::insert().id(1).payload(vec![]))
        .unwrap();
    db.commit(parent).unwrap();
    let mut children = Batch::new();
    for id in 0..Batch::MAX_MUTATIONS as u64 {
        children
            .insert(&Tile {
                id,
                slot: id,
                thumbnail_id: 1,
            })
            .unwrap();
    }
    db.commit(children).unwrap();
    let mut batch = Batch::new();
    assert_eq!(batch.remaining_mutations(), Batch::MAX_MUTATIONS);
    for limit in [0, Batch::MAX_MUTATIONS + 1] {
        assert!(matches!(
            db.stage_delete_page::<Tile>(&mut batch, Tile::THUMBNAIL_ID, 1_u64, limit),
            Err(Error::Limit)
        ));
    }
    let page = db
        .stage_delete_page::<Tile>(&mut batch, Tile::THUMBNAIL_ID, 1_u64, Batch::MAX_MUTATIONS)
        .unwrap();
    assert_eq!(page.staged, Batch::MAX_MUTATIONS);
    assert!(page.exhausted);
    assert!(matches!(batch.delete::<Thumbnail>(1), Err(Error::Limit)));
    assert_eq!(batch.remaining_mutations(), 0);
    db.commit(batch).unwrap();
    assert_eq!(db.cardinality_by_name("Tile").unwrap(), 0);
}
