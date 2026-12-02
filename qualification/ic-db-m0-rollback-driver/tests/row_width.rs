//! Installed row-width costs. Supply a benchmark Wasm and its maximum encoded size.
mod wire_call;
mod wire_frame;
use ic_db_m0_rollback_driver::instance;
use wire_call::call;

#[tokio::test]
#[ignore = "requires the row-width benchmark Wasm"]
async fn profile_row_costs() {
    let wasm = std::fs::read(std::env::var_os("IC_DB_ROW_WIDTH_WASM").unwrap()).unwrap();
    let max: u32 = std::env::var("IC_DB_ROW_WIDTH_MAX")
        .unwrap()
        .parse()
        .unwrap();
    let pic = instance().await.unwrap();
    for size in [1024_u32, 4096, 16384, 30 * 1024, 32768, 65536, 131072] {
        if size > max {
            continue;
        }
        let canister = pic.create_canister().await;
        pic.add_cycles(canister, 5_000_000_000_000).await;
        pic.install_canister(canister, wasm.clone(), vec![], None)
            .await;
        for revision in [1_u64, 2] {
            let before = pic.cycle_balance(canister).await;
            let instructions: u64 =
                call(&pic, canister, "write_profile", 240, &(size, revision)).await;
            let cycles = before - pic.cycle_balance(canister).await;
            println!(
                "row size={size} revision={revision} instructions={instructions} cycles={cycles}"
            );
        }
        for project in [false, true] {
            let bytes = pic
                .query_call(
                    canister,
                    canister,
                    "read_profile",
                    wire_frame::request(241, &project),
                )
                .await
                .unwrap();
            let (revision, instructions): (u64, u64) = wire_frame::response(241, &bytes);
            assert_eq!(revision, 2);
            println!("read size={size} project={project} instructions={instructions}");
        }
    }
    pic.drop().await;
}
