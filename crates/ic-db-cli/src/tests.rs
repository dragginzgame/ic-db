use super::{Action, Command, charged_cycles, parse_console_line};
use ic_db_cli::{PayloadFilters, fixture_codec};

#[test]
fn migration_action_tags_preserve_the_fixture_protocol() {
    use ic_db_cli::MigrationAction::{
        self, Cleanup, Copy, Freeze, Publish, ReadSource, ReadTarget, Seed, Unknown, Validate,
    };
    let known = [
        Seed, Freeze, Copy, Validate, Publish, Cleanup, ReadTarget, ReadSource, Unknown,
    ];
    for (byte, action) in (0u8..).zip(known) {
        assert_eq!(postcard::to_slice(&action, &mut [0; 1]).unwrap(), &[byte]);
    }
    for byte in 0..=u8::MAX {
        let expected = known.get(usize::from(byte)).copied().unwrap_or(Unknown);
        assert_eq!(
            postcard::from_bytes::<MigrationAction>(&[byte]).unwrap(),
            expected
        );
    }
}

#[test]
fn ranked_query_has_its_own_limit_and_excludes_paging() {
    let Some(Action::Query(request)) =
        parse_console_line("query Entry --top 2 --distinct").unwrap()
    else {
        panic!("expected ranked query")
    };
    assert_eq!(request.limit, 2);
    assert!(matches!(
        request.options.rows,
        ic_db_cli::RowMode::DistinctTop
    ));
    assert!(parse_console_line("query Entry --select id,amount --top 2").is_ok());
    for selector in [
        "exists",
        "count",
        "count:id",
        "category,count",
        "category,sum:amount",
    ] {
        let err = parse_console_line(&format!("query Entry --select {selector} --top 2"))
            .err()
            .unwrap();
        assert!(err.to_string().contains("top requires a row projection"));
    }
    for selector in [
        "count:",
        "category,count:amount:extra",
        "category,,count",
        "exists:field",
        "category,exists",
        "distinct-count",
    ] {
        assert!(parse_console_line(&format!("query Entry --select {selector}")).is_err());
    }
    for args in ["--top 2 --limit 3", "--top 0", "--top 33"] {
        assert!(parse_console_line(&format!("query Entry {args}")).is_err());
    }
}

#[test]
fn compound_filter_errors_are_reported_at_command_admission() {
    for command in ["query", "aggregate"] {
        for (args, message) in [
            ("--compare title bogus note", "unknown comparison"),
            ("--text title bogus value", "unknown comparison"),
            ("--length title bogus 1", "unknown comparison"),
            ("--length title eq -x", "unexpected argument"),
            ("--length title eq 4294967296", "unsigned 32-bit length"),
            ("--bool published maybe", "true or false"),
        ] {
            let error = parse_console_line(&format!("{command} Document {args}"))
                .err()
                .unwrap();
            assert!(error.to_string().contains(message), "{error}");
        }
    }
}

#[test]
fn query_and_aggregate_keep_their_own_defaults() {
    let Some(Action::Query(query)) = parse_console_line("query").unwrap() else {
        panic!("expected a query");
    };
    assert_eq!(query.entity, "Entry");
    assert_eq!(query.select.to_string(), "full");
    assert_eq!((query.work, query.limit), (128, 3));

    assert!(parse_console_line("aggregate").is_err());
    let Some(Action::Aggregate {
        selection,
        work,
        page_size,
    }) = parse_console_line("aggregate Entry").unwrap()
    else {
        panic!("expected a retained aggregate");
    };
    assert_eq!(selection.select.to_string(), "count");
    assert_eq!((work, selection.limit, page_size), (2, 32, 2));
}

#[test]
fn console_help_uses_claps_help_subcommand() {
    for command in ["help", "help query", "help aggregate"] {
        let error = parse_console_line(command).err().unwrap();
        assert_eq!(error.kind(), clap::error::ErrorKind::DisplayHelp);
    }
}

fn payload_filters(command: &str) -> PayloadFilters {
    match parse_console_line(command).unwrap().unwrap() {
        Action::Query(request) => request.options.filters.payload,
        Action::Aggregate { selection, .. } => selection.filters.payload,
        Action::Local(_) => panic!("expected a query or aggregate"),
    }
}

#[test]
fn named_payload_filters_keep_their_wire_positions() {
    let filters = super::PayloadFilters {
        minimum: Some(vec![]),
        maximum: None,
        prefix: Some(vec![1]),
        suffix: Some(vec![2]),
        contains: Some(vec![3]),
    };
    let previous = [
        Some(vec![]),
        None,
        Some(vec![1_u8]),
        Some(vec![2]),
        Some(vec![3]),
    ];
    assert_eq!(
        fixture_codec::encode(&filters, 3, super::Direction::Request, super::MAX_BYTES).unwrap(),
        fixture_codec::encode(&previous, 3, super::Direction::Request, super::MAX_BYTES).unwrap(),
    );
}

#[test]
fn query_cursor_argument_checks_framing_before_execution() {
    let tail = "00".repeat(33);
    assert!(parse_console_line(&format!("query Entry --after 0100{tail}")).is_ok());
    for prefix in ["0200", "0103"] {
        let error = parse_console_line(&format!("query Entry --after {prefix}{tail}"))
            .err()
            .unwrap();
        assert_eq!(error.kind(), clap::error::ErrorKind::ValueValidation);
    }
}

#[test]
fn blob_literals_are_exact_bounded_bytes() {
    for (literal, expected) in [
        ("0x", vec![]),
        ("0x00fF80", vec![0, 255, 128]),
        ("0x00", vec![0]),
    ] {
        assert_eq!(
            payload_filters(&format!("query BinaryObject --payload-min {literal}"))
                .minimum
                .unwrap(),
            expected
        );
    }
    let max = format!("0x{}", "ff".repeat(1024));
    assert!(parse_console_line(&format!("query BinaryObject --payload-max {max}")).is_ok());
    for literal in [
        "00ff".to_owned(),
        "0Xff".into(),
        "0xf".into(),
        "0xzz".into(),
        "0xé".into(),
        "0x００".into(),
        format!("{max}00"),
    ] {
        assert!(
            parse_console_line(&format!("query BinaryObject --payload-min {literal}")).is_err()
        );
    }
    assert!(parse_console_line("count BinaryObject").is_ok());
    assert!(parse_console_line("aggregate BinaryObject --select min:payload").is_ok());
    let bounds = payload_filters("aggregate BinaryObject --payload-min 0x --payload-max 0xFF");
    assert_eq!(bounds.minimum, Some(vec![]));
    assert_eq!(bounds.maximum, Some(vec![255]));
    for command in ["query", "aggregate"] {
        let filters = payload_filters(&format!(
            "{command} BinaryObject --payload-prefix 0x00 --payload-suffix 0xfF80"
        ));
        assert_eq!(filters.suffix.unwrap(), [255, 128]);
        for literal in ["0x0".to_owned(), format!("{max}00")] {
            assert!(
                parse_console_line(&format!(
                    "{command} BinaryObject --payload-suffix {literal}"
                ))
                .is_err()
            );
        }
        assert_eq!(
            payload_filters(&format!("{command} BinaryObject --payload-prefix 0x00fF"))
                .prefix
                .unwrap(),
            [0, 255]
        );
        assert!(
            parse_console_line(&format!("{command} BinaryObject --payload-prefix 0x0")).is_err()
        );
        assert!(
            parse_console_line(&format!("{command} BinaryObject --payload-prefix {max}00"))
                .is_err()
        );
    }
}

#[test]
fn console_quotes_preserve_exact_fluent_operands() {
    for (operand, expected) in [
        ("''", ""),
        (r#""a b""#, "a b"),
        (r"a\ b", "a b"),
        (r#""say \"hi\"""#, "say \"hi\""),
        ("'é 🦀'", "é 🦀"),
        (
            "'$HOME $(whoami) `whoami` *.rs ; |'",
            "$HOME $(whoami) `whoami` *.rs ; |",
        ),
    ] {
        for command in ["query", "aggregate"] {
            let cli = parse_console_line(&format!(
                "{command} Document --select min:note --group-min {operand}\r\n"
            ))
            .unwrap();

            let group_bounds = match cli.unwrap() {
                Action::Query(request) => request.options.group_bounds,
                Action::Aggregate { selection, .. } => selection.group_bounds,
                Action::Local(_) => panic!("wrong fluent command"),
            };
            assert_eq!(group_bounds.group_min.as_deref(), Some(expected));
        }
    }
    assert!(matches!(parse_console_line("count 'Document'").unwrap(),
        Some(Action::Local(Command::Count { entity })) if entity == "Document"));
}

#[test]
fn incomplete_console_quotes_and_escapes_refuse_before_admission() {
    for line in [
        "count 'Document",
        "count \"Document",
        "count Document\\",
        "count Document\\\n",
    ] {
        let error = parse_console_line(line)
            .err()
            .expect("incomplete command must refuse");
        assert_eq!(error.kind(), clap::error::ErrorKind::InvalidValue);
        assert!(
            error
                .to_string()
                .contains("unterminated quote or trailing escape")
        );
    }
}

#[test]
fn table_controls_cannot_become_foreground_input_requests() {
    let table = ic_host_text::bordered_table(&["Field"], &[vec!["row\u{5}\n\u{202e}"]]);
    assert!(table.contains(r"row\u{5}\n\u{202e}"));
    assert!(!table.as_bytes().contains(&5));
    assert_eq!(table.lines().count(), 5);
}

#[test]
fn cycle_display_preserves_exact_charges_and_does_not_hide_balance_increases() {
    assert_eq!(charged_cycles(100, 100), "0 cycles charged");
    assert_eq!(charged_cycles(110, 100), "10 cycles charged");
    assert_eq!(
        charged_cycles(5_449_999, 0),
        "5.4M cycles charged (5449999)"
    );
    assert_eq!(
        charged_cycles(5_450_000, 0),
        "5.5M cycles charged (5450000)"
    );
    assert_eq!(
        charged_cycles(9_999_999, 0),
        "10.0M cycles charged (9999999)"
    );
    assert_eq!(
        charged_cycles(u128::MAX, u128::MAX - 5_400_001),
        "5.4M cycles charged (5400001)"
    );
    assert_eq!(
        charged_cycles(100, 110),
        "cycle charge unavailable (balance increased by 10)"
    );
}
