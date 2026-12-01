//! Positional metadata and bounds of the standalone fixture protocol.
use ic_db_cli::fixture_codec::{self, Direction};

#[test]
fn schema_reference_encodes_target_index_and_optional_member_in_order() {
    for (index, member) in [("entry_id,score", None), ("details.entry", Some("entry"))] {
        let fields = ("Entry", "id", Some(index), None::<&str>, member);
        let bytes = fixture_codec::encode(&fields, 2, Direction::Response, 1024).unwrap();
        let named =
            fixture_codec::decode::<ic_db_cli::ReferenceView>(&bytes, 2, Direction::Response, 1024)
                .unwrap();
        assert_eq!(
            (
                named.target_entity.as_str(),
                named.target_field.as_str(),
                named.index.as_deref(),
                named.weak_store.as_deref(),
                named.member.as_deref()
            ),
            fields
        );
        assert_eq!(
            fixture_codec::encode(&named, 2, Direction::Response, 1024).unwrap(),
            bytes
        );
    }
}

#[test]
fn fixture_contains_one_byte_bounded_postcard_value() {
    let frame = fixture_codec::encode(&300_u16, 2, Direction::Response, 11).unwrap();
    assert_eq!(&frame[fixture_codec::HEADER_BYTES..], &[0xac, 0x02]);
    assert_eq!(
        fixture_codec::decode::<u16>(&frame, 2, Direction::Response, 11),
        Ok(300)
    );
    assert!(fixture_codec::encode(&300_u16, 2, Direction::Response, 10).is_err());
    assert!(fixture_codec::decode::<u16>(&frame, 2, Direction::Response, 10).is_err());
    assert!(fixture_codec::decode::<u16>(&frame[..10], 2, Direction::Response, 11).is_err());
    let mut trailing = frame;
    trailing.push(0);
    assert!(fixture_codec::decode::<u16>(&trailing, 2, Direction::Response, 12).is_err());
}
