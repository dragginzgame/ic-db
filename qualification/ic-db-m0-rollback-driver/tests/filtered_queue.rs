//! Installed sparse queue comparison with an independent ordered ID oracle.
mod wire_call;
mod wire_frame;
use ic_db_m0_rollback_driver::{instance, upgrade_stopped};
use ic_testkit::pocket_ic::{CanisterId, nonblocking::PocketIc};
use wire_call::call;

async fn pages(pic: &PocketIc, canister: CanisterId, sparse: bool) -> Vec<u64> {
    let mut cursor: Option<Vec<u8>> = None;
    let mut ids = Vec::new();
    for _ in 0..4 {
        let bytes = pic
            .query_call(
                canister,
                canister,
                "queue_page",
                wire_frame::request(225, &(sparse, cursor)),
            )
            .await
            .unwrap();
        let ((rows, next), instructions): ((Vec<u64>, Option<Vec<u8>>), u64) =
            wire_frame::response(225, &bytes);
        println!("queue sparse={sparse} page instructions={instructions} rows={rows:?}");
        ids.extend(rows);
        if next.is_none() {
            return ids;
        }
        cursor = next;
    }
    panic!("queue did not finish");
}

#[tokio::test]
#[ignore = "requires filtered-queue benchmark Wasm"]
async fn sparse_queue_matches_compound_through_transitions_and_upgrade() {
    let wasm = std::fs::read(std::env::var("IC_DB_QUEUE_WASM").unwrap()).unwrap();
    let pic = instance().await.unwrap();
    for sparse in [false, true] {
        let canister = pic.create_canister().await;
        pic.add_cycles(canister, 3_000_000_000_000).await;
        pic.install_canister(canister, wasm.clone(), vec![], None)
            .await;
        for (first, count, pending, replace) in [
            (0u64, 32u32, false, false),
            (32, 32, false, false),
            (64, 32, false, false),
            (96, 4, true, false),
            (0, 1, true, true),
            (96, 1, false, true),
        ] {
            let before = pic.cycle_balance(canister).await;
            let instructions: u64 = call(
                &pic,
                canister,
                "queue_write",
                224,
                &(sparse, first, count, pending, replace, false),
            )
            .await;
            let cycles = before - pic.cycle_balance(canister).await;
            println!(
                "queue sparse={sparse} first={first} count={count} pending={pending} replace={replace} instructions={instructions} cycles={cycles}"
            );
        }
        let bytes = pic
            .query_call(
                canister,
                canister,
                "queue_size",
                wire_frame::request(226, &()),
            )
            .await
            .unwrap();
        let (entries, size): (u64, u64) = wire_frame::response(226, &bytes);
        println!("queue sparse={sparse} index entries={entries} key_value_bytes={size}");
        assert_eq!(entries, if sparse { 4 } else { 100 });
        let mut expected = vec![0u64, 97, 98, 99];
        expected.sort_by_key(|&id| (id % 7, id));
        assert_eq!(pages(&pic, canister, sparse).await, expected);
        let before = pic.get_stable_memory(canister).await;
        assert!(
            pic.update_call(
                canister,
                canister,
                "queue_write",
                wire_frame::request(224, &(sparse, 99u64, 1u32, false, true, true))
            )
            .await
            .is_err()
        );
        assert_eq!(pic.get_stable_memory(canister).await, before);
        upgrade_stopped(&pic, canister, wasm.clone(), vec![], None)
            .await
            .unwrap();
        assert_eq!(pages(&pic, canister, sparse).await, expected);
    }
    pic.drop().await;
}
