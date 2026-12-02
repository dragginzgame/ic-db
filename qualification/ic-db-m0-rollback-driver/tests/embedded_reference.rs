//! Qualify reference transitions and IC rollback for two equivalent layouts.
mod wire_call;
mod wire_frame;
use ic_db_m0_rollback_driver::{instance, upgrade_stopped};
use wire_call::call;

#[tokio::test]
#[ignore = "requires the embedded-reference fixture Wasm"]
async fn embedded_and_flat_reference_transitions() {
    let wasm = std::fs::read(std::env::var("IC_DB_REFERENCE_WASM").unwrap()).unwrap();
    let pic = instance().await.unwrap();
    for nested in [false, true] {
        let canister = pic.create_canister().await;
        pic.add_cycles(canister, 3_000_000_000_000).await;
        pic.install_canister(canister, wasm.clone(), vec![], None)
            .await;
        for (op, success) in [(0_u8, false), (1, true), (2, false), (3, true), (4, true)] {
            if op == 2 {
                let before = pic.get_stable_memory(canister).await;
                assert!(
                    pic.update_call(
                        canister,
                        canister,
                        "reference_write",
                        wire_frame::request(227, &(nested, 3_u8, true))
                    )
                    .await
                    .is_err()
                );
                assert_eq!(pic.get_stable_memory(canister).await, before);
                upgrade_stopped(&pic, canister, wasm.clone(), vec![], None)
                    .await
                    .unwrap();
            }
            let balance = pic.cycle_balance(canister).await;
            let (ok, instructions): (bool, u64) =
                call(&pic, canister, "reference_write", 227, &(nested, op, false)).await;
            assert_eq!(ok, success);
            let cycles = balance - pic.cycle_balance(canister).await;
            println!(
                "reference nested={nested} op={op} instructions={instructions} cycles={cycles}"
            );
        }
    }
    pic.drop().await;
}
