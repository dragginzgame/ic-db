//! Real Wasm envelope witness with independent row/index byte expectations.

use ic_db_qualification_transport::ByteBuf;
mod envelope_support;

mod wire_frame;
use ic_db_m0_rollback_driver::instance;
use ic_testkit::pocket_ic::ErrorCode;

use std::collections::BTreeMap;

type RawPage = Vec<(Vec<u8>, ByteBuf)>;
type Read = (Vec<u64>, u64, u64);

#[tokio::test]
async fn full_byte_budget_with_eight_indexes() {
    verify_envelope(32, 60).await;
}

#[tokio::test]
async fn full_mutation_budget_with_eight_indexes() {
    verify_envelope(512, 56).await;
}

async fn verify_envelope(count: u16, text_len: u8) {
    let wasm = ic_db_m0_rollback_driver::records_wasm();
    let owned = instance().await.unwrap();
    let pic = &owned;
    let canister = pic.create_canister().await;
    pic.add_cycles(canister, 10_000_000_000_000).await;
    pic.install_canister(canister, wasm.clone(), vec![], None)
        .await;
    let write = async |mode: u8, count: u16, generation: u8, oversized: bool, trap: bool| {
        let before = pic.cycle_balance(canister).await;
        let reply = pic
            .update_call(
                canister,
                canister,
                "envelope_write",
                wire_frame::request(88, &(mode, count, generation, oversized, trap, text_len)),
            )
            .await;
        let cycles = before
            .checked_sub(pic.cycle_balance(canister).await)
            .unwrap();

        (reply, cycles)
    };
    let decode = |bytes: Vec<u8>| wire_frame::response::<(Result<(), u8>, u64)>(88, &bytes);
    let read = async |index: u8, generation: u8| {
        let bytes = pic
            .query_call(
                canister,
                canister,
                "envelope_read",
                wire_frame::request(89, &(index, generation, text_len)),
            )
            .await
            .unwrap();

        wire_frame::response::<Read>(89, &bytes)
    };
    let audit = async |generation: Option<u8>| {
        let mut actual = BTreeMap::new();
        for tag in [2_u8, 3] {
            let mut after: Option<Vec<u8>> = None;
            for step in 0..=usize::from(count) {
                let bytes = pic
                    .query_call(
                        canister,
                        canister,
                        "envelope_raw",
                        wire_frame::request(90, &(tag, &after)),
                    )
                    .await
                    .unwrap();
                let entries: RawPage = wire_frame::response(90, &bytes);
                assert!(entries.len() <= if tag == 2 { 8 } else { 64 });
                let next = entries.last().map(|(key, _)| key.clone());
                for (key, value) in entries {
                    assert!(actual.insert(key, value.into_vec()).is_none());
                }
                if next.is_none() {
                    break;
                }
                assert!(
                    next > after && step < usize::from(count),
                    "raw audit must make bounded progress"
                );
                after = next;
            }
        }
        let expected = generation.map_or_else(BTreeMap::new, |generation| {
            envelope_support::expected(generation, u64::from(count), text_len)
        });
        assert_eq!(actual.len(), expected.len());
        assert!(
            actual == expected,
            "raw rows/indexes differ from independent framing oracle"
        );
    };
    let allocated = async || {
        pic.canister_status(canister, None)
            .await
            .unwrap()
            .memory_metrics
            .wasm_memory_size
    };
    let initial_memory = allocated().await;
    let original = pic.get_stable_memory(canister).await;
    // Four 61-zero-byte components plus namespace/owner make a 513-byte key,
    // while the row is comfortably below 4096 bytes. Refuse before mutation.
    let bytes = pic
        .update_call(
            canister,
            canister,
            "envelope_comparison_write",
            wire_frame::request(93, &(0_u8, 0_u8, 61_u16)),
        )
        .await
        .unwrap();
    let (result, _): (Result<(), u16>, u64) = wire_frame::response(93, &bytes);
    assert_eq!(result, Err(1));
    assert!(pic.get_stable_memory(canister).await == original);
    for (count, oversized) in [(count + 1, false), (1, true)] {
        if oversized && text_len != 60 {
            continue;
        }
        let (reply, cycles) = write(0, count, 0, oversized, false).await;
        let (result, work) = decode(reply.unwrap());
        assert_eq!(result, Err(1));
        assert!(pic.get_stable_memory(canister).await == original);
        eprintln!(
            "envelope refusal count={count} oversized={oversized}: instructions={work} cycles={cycles}"
        );
    }
    let (reply, cycles) = write(0, count, 0, false, false).await;
    let (result, work) = decode(reply.unwrap());
    result.unwrap();
    let populated = pic.get_stable_memory(canister).await;
    eprintln!(
        "envelope insert rows={count}: instructions={work} cycles={cycles} physical_bytes={}",
        populated.len()
    );
    let insert_memory = allocated().await;
    audit(Some(0)).await;
    for index in 0..8 {
        let (ids, revision, work) = read(index, 0).await;
        assert_eq!(ids, (1..=32).collect::<Vec<_>>());
        assert_eq!(revision, 1);
        eprintln!("envelope index {index}: instructions={work}");
    }
    let (reply, cycles) = write(1, count, 0, false, false).await;
    let (result, work) = decode(reply.unwrap());
    result.unwrap();
    assert!(pic.get_stable_memory(canister).await == populated);
    eprintln!("envelope no-op: instructions={work} cycles={cycles}");
    let (reply, _) = write(0, count, 0, false, false).await;
    assert_eq!(decode(reply.unwrap()).0, Err(2));
    assert!(pic.get_stable_memory(canister).await == populated);
    let (reply, _) = write(1, count, 1, false, true).await;
    assert_eq!(reply.unwrap_err().error_code, ErrorCode::CanisterCalledTrap);
    assert!(pic.get_stable_memory(canister).await == populated);
    let (reply, cycles) = write(1, count, 1, false, false).await;
    let (result, work) = decode(reply.unwrap());
    result.unwrap();
    eprintln!("envelope replacement rows={count}: instructions={work} cycles={cycles}");
    let replace_memory = allocated().await;
    audit(Some(1)).await;
    let updated = pic.get_stable_memory(canister).await;
    ic_db_m0_rollback_driver::upgrade_stopped(pic, canister, wasm, vec![], None)
        .await
        .unwrap();
    assert_eq!(read(0, 1).await.1, 2);
    assert!(pic.get_stable_memory(canister).await == updated);
    let (reply, cycles) = write(2, count, 0, false, false).await;
    let (result, work) = decode(reply.unwrap());
    result.unwrap();
    for index in 0..8 {
        let (ids, revision, _) = read(index, 1).await;
        assert!(ids.is_empty());
        assert_eq!(revision, 3);
    }
    eprintln!(
        "envelope delete rows={count}: instructions={work} cycles={cycles} physical_bytes={}",
        pic.get_stable_memory(canister).await.len()
    );
    audit(None).await;
    eprintln!(
        "envelope rows={count} allocated Wasm linear memory in bytes: initial={initial_memory} insert={insert_memory} replace={replace_memory} post_upgrade_delete={}",
        allocated().await
    );
    owned.drop().await;
}
