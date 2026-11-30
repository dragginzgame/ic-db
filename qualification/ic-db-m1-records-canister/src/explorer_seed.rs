//! Additional sample records installed only by the local Explorer.
use crate::{
    Database,
    schema::{
        AccountKey, AccountRow, BigNumbers, BinaryObject, DateRow, DecimalRow, DefaultRow, Details,
        Document, EnumCollectionsRow, EnumRow, EnvelopeRow, FloatRow, IdentityRow, KeyRow,
        Lifecycle, LifecycleCounts, LifecycleSet, ListNode, ListRow, ManagedRow, MapRow, MapTree,
        MapTreeRow, NarrowNumbers, NestedPayload, NestedRow, Numbered, OptionalLink, PrincipalKey,
        Rates, Sample, Samples, Scores, SetRow, SignedKey, SubaccountKey, TimeRow, UlidRow,
        WideKey, WideNumbers,
    },
};
use ic_db::{
    Account, Batch, Date, Decimal, Duration, Error, Float32, Float64, Principal, Timestamp, U256,
    Ulid,
};

pub(super) fn populate(db: &mut Database) -> Result<(), Error> {
    // The baseline already uses key 1. Each batch adds one example per entity and
    // commits its references together. Documents point to the existing six entries.
    for n in 1..=6u8 {
        let id = u64::from(n) + 1;
        let rank = i16::from(n);
        let zone = n % 2 == 0;
        let owner = Principal::from_slice(&[n, 1]);
        let sub = [n; 32];
        let account = Account {
            owner,
            subaccount: Some(sub),
        };
        let ulid = Ulid::from_u128(u128::from(id));
        let wide = U256::from_be_bytes([n; 32]);
        let signed = -i128::from(id);
        let timestamp = Timestamp::from_millis(1_700_000_000_000 + i64::from(n) * 86_400_000);
        let date = Date::try_from_days_since_epoch(20_000 + i32::from(n)).unwrap();
        let duration = Duration::from_secs(id);
        let decimal = Decimal::try_new(i128::from(n) * 125, 2).unwrap();
        let state = match n % 3 {
            0 => Lifecycle::Archived,
            1 => Lifecycle::Draft,
            _ => Lifecycle::Ready,
        };
        let mut batch = Batch::at_for_test(timestamp);
        batch.insert(&Document {
            id,
            entry_id: u64::from(n),
            title: format!("Field report {n}"),
            note: zone.then(|| "Reviewed".into()),
            published: zone,
            score: i64::from(n) * 10,
            previous_score: None,
            priority: zone.then_some(id),
        })?;
        batch.insert(&IdentityRow {
            id,
            owner,
            optional: zone.then_some(owner),
        })?;
        batch.insert(&BinaryObject {
            id,
            payload: vec![0, n, 255],
            optional: zone.then(|| vec![n]),
        })?;
        batch.insert(&WideNumbers {
            id,
            signed,
            unsigned: u128::from(id) << 80,
            optional_signed: zone.then_some(signed),
            optional_unsigned: None,
        })?;
        batch.insert(&NarrowNumbers {
            id,
            signed8: -(n as i8),
            signed16: -rank,
            signed32: i32::from(n),
            unsigned8: n,
            unsigned16: n.into(),
            unsigned32: n.into(),
            optional_signed8: None,
            optional_signed16: None,
            optional_signed32: None,
            optional_unsigned8: Some(n),
            optional_unsigned16: None,
            optional_unsigned32: None,
        })?;
        batch.insert(&OptionalLink {
            id,
            next: (n > 1).then_some(id - 1),
        })?;
        batch.insert(&EnumRow {
            id,
            state,
            previous: None,
        })?;
        batch.insert(&EnumCollectionsRow {
            id,
            counts: LifecycleCounts([(state, Some(n.into()))].into()),
            states: LifecycleSet([state].into()),
        })?;
        let details = Details {
            label: format!("point{n}"),
            x: n.into(),
        };
        batch.insert(&NestedRow {
            id,
            meta: zone.then_some(details.clone()),
            payload: NestedPayload::Data(details),
        })?;
        batch.insert(&ListRow {
            id,
            labels: Some(vec![format!("L{n}")]),
            numbers: Samples(vec![Sample(n.into())]),
            trees: vec![ListNode { children: vec![] }],
        })?;
        batch.insert(&SetRow {
            id,
            scores: Scores([-rank, rank].into()),
        })?;
        batch.insert(&MapRow {
            id,
            values: Rates([(rank, Some("high".into())), (-rank, None)].into()),
        })?;
        batch.insert(&MapTreeRow {
            id,
            tree: MapTree([(n.into(), MapTree::default())].into()),
        })?;
        batch.insert(&BigNumbers {
            id,
            value: wide,
            maybe: zone.then_some(wide),
            zone,
        })?;
        let value = Float64::try_new(f64::from(n) / 4.).unwrap();
        batch.insert(&FloatRow {
            id,
            small: Float32::try_new(f32::from(n) / 2.).unwrap(),
            value,
            maybe: zone.then_some(value),
            zone,
        })?;
        batch.insert(&AccountRow {
            id,
            sub,
            value: account,
            maybe: zone.then_some(account),
            zone,
        })?;
        batch.insert(&UlidRow {
            id,
            value: ulid,
            maybe: zone.then_some(ulid),
            zone,
        })?;
        batch.insert(&DateRow {
            id,
            value: date,
            maybe: zone.then_some(date),
            zone,
        })?;
        batch.insert(&TimeRow {
            id,
            timestamp,
            duration,
            maybe: zone.then_some(timestamp),
            delay: zone.then_some(duration),
            zone,
        })?;
        batch.insert(&DecimalRow {
            id,
            value: decimal,
            maybe: zone.then_some(decimal),
            zone,
        })?;
        batch.insert(&KeyRow {
            id: ulid,
            owner: Some(id),
            value: id,
        })?;
        batch.insert(&Numbered {
            id,
            target: Some(ulid),
        })?;
        batch.insert(&SignedKey {
            id: signed,
            peer: Some(wide),
            rank: id,
        })?;
        batch.insert(&WideKey {
            id: wide,
            peer: Some(signed),
            rank: id,
        })?;
        batch.insert_input(DefaultRow::insert().id(id).label(Some(format!("draft{n}"))))?;
        batch.insert_input(ManagedRow::insert().id(id).body(format!("Revision {n}")))?;
        batch.insert(&PrincipalKey {
            id: owner,
            next: None,
            rank: id,
        })?;
        batch.insert(&AccountKey {
            id: account,
            peer: Some(sub),
            rank: id,
        })?;
        batch.insert(&SubaccountKey {
            id: sub,
            peer: Some(account),
            rank: id,
        })?;
        batch.insert(&EnvelopeRow {
            id,
            a: format!("Group {n}"),
            b: "West".into(),
            c: "Active".into(),
            d: "Public".into(),
            padding: vec![n; 8],
        })?;
        db.commit(batch)?;
    }
    Ok(())
}
