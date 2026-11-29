//! Console group selection uses the same typed semantics in both execution modes.

use ic_db_m0_rollback_driver::instance;
use ic_db_qualification_transport::FixtureGroupOrder;
use ic_db_qualification_transport::{ByteBuf, ConsolePage, PayloadFilters, RowFilters};
mod wire_frame;

use ic_db_qualification_transport::{RetainedPhase, RetainedProgress as Progress};

#[tokio::test]
async fn text_bounds_preserve_exact_values_and_retained_progress() {
    let wasm = ic_db_m0_rollback_driver::records_wasm();
    let owned = instance().await.unwrap();
    let pic = &owned;
    let canister = pic.create_canister().await;
    pic.add_cycles(canister, 3_000_000_000_000).await;
    pic.install_canister(canister, wasm.clone(), vec![], None)
        .await;

    let utf8 = "é".repeat(32);
    let too_long = "é".repeat(33);
    // One group isolates exact text admission/order from numeric parsing and absence.
    for (note, lower, upper, expected, valid) in [
        (None, None, None, Some("—"), true),
        (None, Some(""), None, None, true),
        (Some(""), Some(""), Some(""), Some(""), true),
        (Some("10"), Some("2"), None, None, true),
        (Some("2"), None, Some("10"), None, true),
        (Some("None"), Some("None"), Some("None"), Some("None"), true),
        (
            Some(utf8.as_str()),
            Some(utf8.as_str()),
            Some(utf8.as_str()),
            Some(utf8.as_str()),
            true,
        ),
        (Some("a"), Some("z"), Some("a"), None, true),
        (Some("a"), Some(too_long.as_str()), None, None, false),
        (Some("a"), Some("z"), Some(too_long.as_str()), None, false),
    ] {
        let row = ("Document", note, false, Some(0_u64), -10_i64, None::<i64>);
        let reply = pic
            .update_call(
                canister,
                canister,
                "replace_document",
                wire_frame::request(8, &row),
            )
            .await
            .unwrap();
        assert_eq!(wire_frame::response::<Result<(), u8>>(8, &reply), Ok(()));
        let expected_rows: Vec<Vec<String>> = expected
            .into_iter()
            .map(|text| vec!["1".into(), text.into()])
            .collect();
        for select in ["entry_id,min:note", "entry_id,max:note"] {
            let request = (
                "Document",
                None::<Vec<u8>>,
                3_u32,
                (None::<u64>, None::<u64>, None::<u64>),
                Vec::<String>::new(),
                false,
                128_u32,
                4096_u32,
                select,
                (
                    false,
                    (lower, upper),
                    Some(FixtureGroupOrder::Key),
                    RowFilters::default(),
                ),
            );
            let before = pic.get_stable_memory(canister).await;
            let reply = pic
                .query_call(
                    canister,
                    canister,
                    "query",
                    wire_frame::request(3, &request),
                )
                .await
                .unwrap();
            let page = wire_frame::response::<Result<ConsolePage, String>>(3, &reply);
            assert_eq!(page.is_ok(), valid, "{select}: {lower:?}..{upper:?}");
            if valid {
                assert_eq!(page.unwrap().page.rows, expected_rows);
            }
            assert_eq!(pic.get_stable_memory(canister).await, before);

            let selection = (
                "Document",
                select,
                (None::<u64>, None::<u64>, None::<u64>),
                3_u32,
                (lower, upper),
                Some(FixtureGroupOrder::Key),
                RowFilters::default(),
                (Vec::<String>::new(), false),
            );
            let reply = pic
                .update_call(
                    canister,
                    canister,
                    "aggregate_start",
                    wire_frame::request(120, &selection),
                )
                .await
                .unwrap();
            let handle = wire_frame::response::<Result<Vec<u8>, String>>(120, &reply);
            assert_eq!(handle.is_ok(), valid);
            if !valid {
                assert_eq!(pic.get_stable_memory(canister).await, before);
                continue;
            }
            let handle = handle.unwrap();
            let mut sequence = 0_u64;
            let mut complete = false;
            for _ in 0..4 {
                let request = (
                    &selection,
                    &handle,
                    sequence,
                    1_u32,
                    4096_u32,
                    1_u32,
                    None::<Vec<u8>>,
                );
                let reply = pic
                    .update_call(
                        canister,
                        canister,
                        "aggregate_resume",
                        wire_frame::request(121, &request),
                    )
                    .await
                    .unwrap();
                let step = wire_frame::response::<Result<Progress, String>>(121, &reply).unwrap();
                sequence = step.sequence;
                if let RetainedPhase::Complete(ic_db_qualification_transport::DisplayPage {
                    rows: page_rows,
                    next,
                    ..
                }) = step.phase
                {
                    assert_eq!(page_rows, expected_rows);
                    assert!(next.is_none());
                    complete = true;
                    break;
                }
                assert_eq!(step.phase, RetainedPhase::Running);

                if note == Some(utf8.as_str()) {
                    let mut changed = selection.clone();
                    changed.4.0 = Some("different");
                    let request = (
                        &changed,
                        &handle,
                        sequence,
                        1_u32,
                        4096_u32,
                        1_u32,
                        None::<Vec<u8>>,
                    );
                    let checkpoint = pic.get_stable_memory(canister).await;
                    let reply = pic
                        .update_call(
                            canister,
                            canister,
                            "aggregate_resume",
                            wire_frame::request(121, &request),
                        )
                        .await
                        .unwrap();
                    assert!(wire_frame::response::<Result<Progress, String>>(121, &reply).is_err());
                    assert_eq!(pic.get_stable_memory(canister).await, checkpoint);
                    ic_db_m0_rollback_driver::upgrade_stopped(
                        pic,
                        canister,
                        wasm.clone(),
                        vec![],
                        None,
                    )
                    .await
                    .unwrap();
                }
            }
            assert!(complete, "bounded input must finish");
            let reply = pic
                .update_call(
                    canister,
                    canister,
                    "aggregate_cancel",
                    wire_frame::request(122, &handle),
                )
                .await
                .unwrap();
            assert_eq!(
                wire_frame::response::<Result<(), String>>(122, &reply),
                Ok(())
            );
        }
    }
    owned.drop().await;
}

#[tokio::test]
async fn descending_group_keys_survive_upgrade_and_page_in_selected_order() {
    let wasm = ic_db_m0_rollback_driver::records_wasm();
    let owned = instance().await.unwrap();
    let pic = &owned;
    let canister = pic.create_canister().await;
    pic.add_cycles(canister, 3_000_000_000_000).await;
    pic.install_canister(canister, wasm.clone(), vec![], None)
        .await;

    // Independent results for the fixture's alternating categories and six amounts.
    for (select, odd, even) in [
        ("category,count", "3", "3"),
        ("category,min:amount", "11", "20"),
        ("category,max:amount", "51", "60"),
        ("category,sum:amount", "93", "120"),
        ("category,avg:amount", "31", "40"),
        ("category,distinct-count:amount", "3", "3"),
    ] {
        let request = (
            "Entry",
            None::<Vec<u8>>,
            2_u32,
            (None::<u64>, None::<u64>, None::<u64>),
            Vec::<String>::new(),
            false,
            128_u32,
            4096_u32,
            select,
            (
                false,
                (None::<String>, None::<String>),
                Some(FixtureGroupOrder::KeyDesc),
                RowFilters::default(),
            ),
        );
        let before = pic.get_stable_memory(canister).await;
        let reply = pic
            .query_call(
                canister,
                canister,
                "query",
                wire_frame::request(3, &request),
            )
            .await
            .unwrap();
        let page = wire_frame::response::<Result<ConsolePage, String>>(3, &reply).unwrap();
        let expected = vec![
            vec!["1".to_string(), odd.into()],
            vec!["0".to_string(), even.into()],
        ];
        assert_eq!(page.page.rows, expected, "{select}");
        assert!(page.page.next.is_none());
        assert_eq!(pic.get_stable_memory(canister).await, before);
    }

    let selection = (
        "Entry",
        "category,count",
        (None::<u64>, None::<u64>, None::<u64>),
        2_u32,
        (None::<String>, None::<String>),
        Some(FixtureGroupOrder::KeyDesc),
        RowFilters::default(),
        (Vec::<String>::new(), false),
    );
    let reply = pic
        .update_call(
            canister,
            canister,
            "aggregate_start",
            wire_frame::request(120, &selection),
        )
        .await
        .unwrap();
    let handle = wire_frame::response::<Result<Vec<u8>, String>>(120, &reply).unwrap();
    let mut sequence = 0_u64;
    let mut cursor = None::<Vec<u8>>;
    let mut rows = Vec::new();
    let mut finished = false;
    for step_number in 0..8 {
        let request = (
            &selection, &handle, sequence, 2_u32, 4096_u32, 1_u32, &cursor,
        );
        let reply = pic
            .update_call(
                canister,
                canister,
                "aggregate_resume",
                wire_frame::request(121, &request),
            )
            .await
            .unwrap();
        let step = wire_frame::response::<Result<Progress, String>>(121, &reply).unwrap();
        sequence = step.sequence;
        if let RetainedPhase::Complete(ic_db_qualification_transport::DisplayPage {
            rows: page_rows,
            next,
            ..
        }) = step.phase
        {
            cursor = next;
            assert_eq!(page_rows.len(), 1);
            rows.extend(page_rows);
            if cursor.is_none() {
                finished = true;
                break;
            }
        } else {
            assert_eq!(step.phase, RetainedPhase::Running);

            assert!(cursor.is_none());
        }
        if step_number == 0 || cursor.is_some() {
            // Recover both accumulation and already-selected output after upgrade.
            ic_db_m0_rollback_driver::upgrade_stopped(pic, canister, wasm.clone(), vec![], None)
                .await
                .unwrap();
            let mut changed = selection.clone();
            changed.5 = Some(FixtureGroupOrder::Key);
            let request = (&changed, &handle, sequence, 2_u32, 4096_u32, 1_u32, &cursor);
            let before = pic.get_stable_memory(canister).await;
            let reply = pic
                .update_call(
                    canister,
                    canister,
                    "aggregate_resume",
                    wire_frame::request(121, &request),
                )
                .await
                .unwrap();
            assert!(wire_frame::response::<Result<Progress, String>>(121, &reply).is_err());
            assert_eq!(pic.get_stable_memory(canister).await, before);
        }
    }
    assert!(finished, "bounded input and completed pages must finish");
    assert_eq!(rows, vec![vec!["1", "3"], vec!["0", "3"]]);
    owned.drop().await;
}

#[tokio::test]
async fn blob_console_preserves_empty_absent_and_refusal_boundaries() {
    let wasm = ic_db_m0_rollback_driver::records_wasm();
    let owned = instance().await.unwrap();
    let pic = &owned;
    let canister = pic.create_canister().await;
    pic.add_cycles(canister, 3_000_000_000_000).await;
    pic.install_canister(canister, wasm.clone(), vec![], None)
        .await;
    let query_with_filters = async |entity: &str,
                                    select: &str,
                                    payload: PayloadFilters,
                                    presence: [Option<&str>; 2],
                                    bytes: u32| {
        let request = (
            entity,
            None::<Vec<u8>>,
            32_u32,
            (None::<u64>, None::<u64>, None::<u64>),
            Vec::<String>::new(),
            false,
            128_u32,
            bytes,
            select,
            (
                false,
                (None::<String>, None::<String>),
                None::<String>,
                RowFilters {
                    payload,
                    present: presence[0].map(str::to_owned),
                    absent: presence[1].map(str::to_owned),
                    ..Default::default()
                },
            ),
        );
        let before = pic.get_stable_memory(canister).await;
        let reply = pic
            .query_call(
                canister,
                canister,
                "query",
                wire_frame::request(3, &request),
            )
            .await
            .unwrap();
        assert_eq!(pic.get_stable_memory(canister).await, before);

        wire_frame::response::<Result<ConsolePage, String>>(3, &reply)
    };
    let query_with_prefix = async |entity: &str, select: &str, lower, upper, prefix, bytes| {
        query_with_filters(
            entity,
            select,
            PayloadFilters {
                minimum: lower,
                maximum: upper,
                prefix,
                ..Default::default()
            },
            [None, None],
            bytes,
        )
        .await
    };
    let query = async |entity: &str, select: &str, lower, upper, bytes| {
        query_with_prefix(entity, select, lower, upper, None, bytes).await
    };
    for (payload, optional, hex) in [
        (vec![], None, "0x"),
        (vec![0], Some(vec![]), "0x00"),
        (vec![0, 255, 128], Some(vec![255]), "0x00ff80"),
    ] {
        let present = optional.is_some();
        let expected_optional = match &optional {
            None => "—",
            Some(v) if v.is_empty() => "0x",
            _ => "0xff",
        };
        let request = (
            (ByteBuf::from(payload.clone()), optional.map(ByteBuf::from)),
            false,
        );
        let reply = pic
            .update_call(
                canister,
                canister,
                "replace_binary_object",
                wire_frame::request(14, &request),
            )
            .await
            .unwrap();
        assert_eq!(wire_frame::response::<Result<(), u8>>(14, &reply), Ok(()));
        ic_db_m0_rollback_driver::upgrade_stopped(pic, canister, wasm.clone(), vec![], None)
            .await
            .unwrap();
        for (presence, matched) in [
            ([Some("optional"), None], present),
            ([None, Some("optional")], !present),
        ] {
            let page = query_with_filters(
                "BinaryObject",
                "optional",
                Default::default(),
                presence,
                4096,
            )
            .await
            .unwrap();
            let expected = if matched {
                vec![vec![expected_optional]]
            } else {
                vec![]
            };
            assert_eq!(page.page.rows, expected);
        }
        for needle in [vec![], vec![255], vec![255, 255], vec![0, 255], vec![128]] {
            let matched = needle.is_empty() || payload.windows(needle.len()).any(|w| w == needle);
            let page = query_with_filters(
                "BinaryObject",
                "payload",
                PayloadFilters {
                    contains: Some(needle),
                    ..Default::default()
                },
                [None, None],
                4096,
            )
            .await
            .unwrap();
            assert_eq!(
                page.page.rows,
                if matched {
                    vec![vec![hex.to_owned()]]
                } else {
                    vec![]
                }
            );
        }
        for suffix in [vec![], vec![255], vec![128], vec![0], vec![255, 128]] {
            let page = query_with_filters(
                "BinaryObject",
                "payload",
                PayloadFilters {
                    suffix: Some(suffix.clone()),
                    ..Default::default()
                },
                [None, None],
                4096,
            )
            .await
            .unwrap();
            let expected = if payload.ends_with(&suffix) {
                vec![vec![hex.to_owned()]]
            } else {
                vec![]
            };
            assert_eq!(page.page.rows, expected);
        }
        for prefix in [
            vec![],
            vec![0],
            vec![0, 255],
            vec![255],
            vec![0, 255, 128, 0],
        ] {
            let page = query_with_prefix(
                "BinaryObject",
                "payload",
                None,
                None,
                Some(prefix.clone()),
                4096,
            )
            .await
            .unwrap();
            let expected = if payload.starts_with(&prefix) {
                vec![vec![hex.to_owned()]]
            } else {
                vec![]
            };
            assert_eq!(page.page.rows, expected);
        }
        for select in ["payload", "min:payload", "max:payload"] {
            let page = query(
                "BinaryObject",
                select,
                Some(payload.clone()),
                Some(payload.clone()),
                4096,
            )
            .await
            .unwrap();
            assert_eq!(page.page.rows, vec![vec![hex]]);
        }
        assert_eq!(
            query("BinaryObject", "optional", None, None, 4096)
                .await
                .unwrap()
                .page
                .rows,
            vec![vec![expected_optional]]
        );
        assert_eq!(
            query("BinaryObject", "payload,count", None, None, 4096)
                .await
                .unwrap()
                .page
                .rows,
            vec![vec![hex, "1"]]
        );
        for (select, expected) in [
            ("distinct-count:optional", vec![vec!["1"]]),
            ("optional,count", vec![vec![expected_optional, "1"]]),
            (
                "optional,count:optional",
                vec![vec![
                    expected_optional,
                    if expected_optional == "—" { "0" } else { "1" },
                ]],
            ),
        ] {
            assert_eq!(
                query("BinaryObject", select, None, None, 4096)
                    .await
                    .unwrap()
                    .page
                    .rows,
                expected,
            );
        }
        assert!(
            query("BinaryObject", "payload", None, None, 1)
                .await
                .unwrap_err()
                .contains("exceeds the output budget")
        );
    }
    for (entity, suffix) in [("BinaryObject", vec![0; 1025]), ("Entry", vec![])] {
        assert!(
            query_with_filters(
                entity,
                "id",
                PayloadFilters {
                    suffix: Some(suffix),
                    ..Default::default()
                },
                [None, None],
                4096
            )
            .await
            .is_err()
        );
    }
    assert!(
        query_with_prefix(
            "BinaryObject",
            "payload",
            None,
            None,
            Some(vec![0; 1025]),
            4096
        )
        .await
        .is_err()
    );
    assert!(
        query_with_prefix("Entry", "id", None, None, Some(vec![]), 4096)
            .await
            .is_err()
    );
    assert!(
        query("BinaryObject", "payload", Some(vec![1; 1025]), None, 4096)
            .await
            .is_err()
    );
    assert!(
        query("Entry", "id", Some(vec![]), None, 4096)
            .await
            .unwrap_err()
            .contains("apply to BinaryObject")
    );
    assert!(
        query("BinaryObject", "sum:payload", None, None, 4096)
            .await
            .is_err()
    );
    assert!(
        query(
            "BinaryObject",
            "payload",
            Some(vec![255]),
            Some(vec![]),
            4096
        )
        .await
        .unwrap()
        .page
        .rows
        .is_empty()
    );
    owned.drop().await;
}
