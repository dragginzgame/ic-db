//! Compare complete indexed insert calls and prove IC message rollback and upgrade.
mod wire_call;
mod wire_frame;
use ic_db_m0_rollback_driver::{instance, upgrade_stopped};
use wire_call::call;

#[tokio::test]
#[ignore = "requires the integer-identity benchmark Wasm"]
async fn issued_keys_survive_upgrade_and_traps_restore_the_sequence() {
    let wasm = std::fs::read(std::env::var("IC_DB_IDENTITY_WASM").unwrap()).unwrap();
    let pic = instance().await.unwrap();
    for kind in 0..5u8 {
        let canister = pic.create_canister().await;
        pic.add_cycles(canister, 3_000_000_000_000).await;
        pic.install_canister(canister, wasm.clone(), vec![], None)
            .await;
        for ordinal in 1..=3u32 {
            if ordinal == 3 {
                let backing = pic.get_stable_memory(canister).await;
                assert!(
                    pic.update_call(
                        canister,
                        canister,
                        "identity_insert",
                        wire_frame::request(222, &(kind, ordinal, true))
                    )
                    .await
                    .is_err()
                );
                assert_eq!(pic.get_stable_memory(canister).await, backing);
                pic.advance_time(std::time::Duration::from_secs(600)).await;
                pic.tick().await;
                upgrade_stopped(&pic, canister, wasm.clone(), vec![], None)
                    .await
                    .unwrap();
            }
            let before = pic.cycle_balance(canister).await;
            let (id, instructions, (writes, bytes)): (u128, u64, (u64, u64)) = call(
                &pic,
                canister,
                "identity_insert",
                222,
                &(kind, ordinal, false),
            )
            .await;
            if kind < 4 {
                assert_eq!(id, u128::from(ordinal));
            }
            let cycles = before - pic.cycle_balance(canister).await;
            println!(
                "identity kind={kind} ordinal={ordinal} instructions={instructions} cycles={cycles} writes={writes} bytes={bytes}"
            );
        }
        let bytes = pic
            .query_call(
                canister,
                canister,
                "identity_key_sizes",
                wire_frame::request(223, &()),
            )
            .await
            .unwrap();
        let sizes = wire_frame::response::<(u32, u32)>(223, &bytes);
        let width = [4, 8, 4, 8, 16][usize::from(kind)];
        assert_eq!(sizes, (5 + width, 10 + width));
        println!("identity kind={kind} row/index key bytes={sizes:?}");
    }
    pic.drop().await;
}
