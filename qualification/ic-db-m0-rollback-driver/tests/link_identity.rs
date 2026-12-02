//! Installed exact reads, bounded pages and storage for scalar and composite link identities.
mod artifact;
mod wire_call;
mod wire_frame;
use ic_db_m0_rollback_driver::{instance, upgrade_stopped};
use wire_call::call;
type LinkValue = (u32, u32, u8);
type LinkPage = (Vec<LinkValue>, Option<Vec<u8>>);

#[tokio::test]
#[ignore = "requires the four link identity qualification artifacts"]
async fn compare_link_identities() {
    let dir = std::path::PathBuf::from(std::env::var_os("IC_DB_LINK_DIR").unwrap());
    let pic = instance().await.unwrap();
    let mut baseline_exports = None;
    for layout in ["link-identity", "packed-link", "native-link", "quad-link"] {
        let (wasm, facts) =
            artifact::read(std::fs::File::open(dir.join(format!("{layout}.wasm"))).unwrap())
                .unwrap();
        assert_eq!(
            baseline_exports.get_or_insert_with(|| facts.exports.clone()),
            &facts.exports
        );
        let canister = pic.create_canister().await;
        pic.add_cycles(canister, 3_000_000_000_000).await;
        println!(
            "layout={layout} wasm_bytes={} code_section_bytes={}",
            facts.identity.bytes, facts.code_section_bytes
        );
        pic.install_canister(canister, wasm.clone(), vec![], None)
            .await;
        for (first, count) in [
            (0u32, 1u32),
            (1, 31),
            (32, 32),
            (64, 32),
            (96, 31),
            (127, 1),
        ] {
            let before = pic.cycle_balance(canister).await;
            let instructions: u64 = call(&pic, canister, "link_insert", 228, &(first, count)).await;
            let cycles = before - pic.cycle_balance(canister).await;
            println!(
                "layout={layout} insert first={first} count={count} instructions={instructions} cycles={cycles}"
            );
        }
        for peer in [8u32, 16] {
            let bytes = pic
                .query_call(
                    canister,
                    canister,
                    "link_lookup",
                    wire_frame::request(229, &(3u32, peer)),
                )
                .await
                .unwrap();
            let (row, instructions): (Option<LinkValue>, u64) = wire_frame::response(229, &bytes);
            assert_eq!(
                row,
                (peer < 16).then_some((3, peer, ((peer * 8 + 3) % 3) as u8))
            );
            println!("layout={layout} lookup peer={peer} instructions={instructions}");
        }
        let mut cursor: Option<Vec<u8>> = None;
        let mut all = Vec::new();
        for page in 0..4 {
            if page == 2 {
                upgrade_stopped(&pic, canister, wasm.clone(), vec![], None)
                    .await
                    .unwrap();
            }
            let bytes = pic
                .query_call(
                    canister,
                    canister,
                    "link_page",
                    wire_frame::request(230, &(3u32, cursor)),
                )
                .await
                .unwrap();
            let ((rows, next), instructions): (LinkPage, u64) = wire_frame::response(230, &bytes);
            assert_eq!(rows.len(), if page == 3 { 1 } else { 5 });
            assert_eq!(next.is_some(), page < 3);
            println!(
                "layout={layout} page={page} instructions={instructions} cursor_bytes={}",
                next.as_ref().map_or(0, Vec::len)
            );
            all.extend(rows);
            cursor = next;
        }
        assert_eq!(
            all,
            (0..16)
                .map(|peer| (3, peer, ((8 * peer + 3) % 3) as u8))
                .collect::<Vec<_>>()
        );
        let bytes = pic
            .query_call(
                canister,
                canister,
                "link_storage",
                wire_frame::request(231, &()),
            )
            .await
            .unwrap();
        let counts: [(u64, u64); 2] = wire_frame::response(231, &bytes);
        assert_eq!(counts[0].0, 128);
        assert_eq!(
            counts[1].0,
            if layout == "link-identity" { 256 } else { 128 }
        );
        println!("layout={layout} row_and_index_counts_bytes={counts:?}");
        for first in [0u32, 32, 64, 96] {
            let instructions: u64 = call(&pic, canister, "link_receipts", 232, &first).await;
            println!("layout={layout} receipt_batch first={first} instructions={instructions}");
        }
        let bytes = pic
            .query_call(
                canister,
                canister,
                "link_storage",
                wire_frame::request(231, &()),
            )
            .await
            .unwrap();
        let totals: [(u64, u64); 2] = wire_frame::response(231, &bytes);
        assert_eq!(totals[0].0, 256);
        assert_eq!(totals[1].0, counts[1].0 + 128);
        println!("layout={layout} including_receipts={totals:?}");
        pic.stop_canister(canister, None).await.unwrap();
        pic.delete_canister(canister, None).await.unwrap();
    }
    pic.drop().await;
}
