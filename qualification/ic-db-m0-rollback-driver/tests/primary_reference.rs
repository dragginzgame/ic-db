//! Compare primary-key-backed references with and without a secondary query index.
mod wire_call;
mod wire_frame;
use ic_db_m0_rollback_driver::{instance, upgrade_stopped};
use wire_call::call;

#[tokio::test]
#[ignore = "requires matched primary-reference and secondary-reference-control Wasms"]
async fn compare_secondary_index_cost() {
    let dir = std::path::PathBuf::from(std::env::var_os("IC_DB_REVERSE_DIR").unwrap());
    let pic = instance().await.unwrap();
    for layout in ["primary-reference", "secondary-reference-control"] {
        let wasm = std::fs::read(dir.join(format!("{layout}.wasm"))).unwrap();
        for pages in [false, true] {
            let id = pic.create_canister().await;
            pic.add_cycles(id, 3_000_000_000_000).await;
            pic.install_canister(id, wasm.clone(), vec![], None).await;
            for (op, expected) in [(1u8, false), (0, true), (1, true), (2, false), (3, true)] {
                if op == 2 {
                    upgrade_stopped(&pic, id, wasm.clone(), vec![], None)
                        .await
                        .unwrap();
                    let reply = pic
                        .query_call(id, id, "reverse_storage", wire_frame::request(234, &()))
                        .await
                        .unwrap();
                    let (entries, bytes): (u64, u64) = wire_frame::response(234, &reply);
                    assert_eq!(
                        entries,
                        if layout == "primary-reference" {
                            0
                        } else if pages {
                            31
                        } else {
                            1
                        }
                    );
                    println!(
                        "{layout} pages={pages} secondary entries={entries} occupied_bytes={bytes}"
                    );
                }
                let before = pic.cycle_balance(id).await;
                let (ok, instructions): (bool, u64) =
                    call(&pic, id, "reverse_write", 233, &(pages, op)).await;
                assert_eq!(ok, expected);
                println!(
                    "{layout} pages={pages} op={op} ok={ok} instructions={instructions} cycles={}",
                    before - pic.cycle_balance(id).await
                );
            }
            pic.stop_canister(id, None).await.unwrap();
            pic.delete_canister(id, None).await.unwrap();
        }
    }
    pic.drop().await;
}
