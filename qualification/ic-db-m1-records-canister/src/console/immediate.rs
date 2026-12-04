//! Synchronous execution of the aggregate forms shared with retained jobs.
use super::{
    AmountOnly, AverageAmount, CategoryOnly, EntryIdOnly, NoteOnly, OptionalDecimal, Page,
    PriorityOnly, Query, TotalAmount, TotalDecimal, TotalPriority, TotalScore, ZoneOnly,
    blob::{self, Optional, Payload},
    display_groups as display_counts, display_summary, display_value as display_optional, optional,
};
use crate::schema::{BinaryObject, DecimalRow, Document, Entry};
use ic_db::{Aggregate, GroupValue};
use ic_db_cli::selector::{
    FixtureSelect::{self, Grouped, Scalar},
    Operation::*,
};

fn display_count(result: Aggregate<u64>) -> Page {
    super::display_scalar(result, "count")
}

fn display_values<K, R>(
    result: Aggregate<Vec<GroupValue<K, R>>>,
    columns: [&str; 2],
    key: fn(K) -> String,
    render: fn(R) -> String,
) -> Page {
    super::aggregate_page(result, |rows| {
        super::value_table(rows, &columns, key, render)
    })
}

fn display_blob_extremum(result: Aggregate<Option<Optional>>) -> Page {
    display_optional(result, "optional", |r| blob::optional_hex(r.optional))
}

macro_rules! immediate {
    ($name:ident, $immediate:ident for $entity:ident ($query:ident) {
        $($shape:ident { $($variant:ident $([$bound:ident])? $($mode:ident)? => $text:pat => $operation:expr => $render:expr;)+ })+
    }) => {
        pub(super) fn $immediate(
            $query: Query<'_, $entity>,
            selector: &FixtureSelect,
        ) -> Result<Page, String> {
            match selector.as_ref() {
                $($($text => immediate!(@run $($mode)?; $operation, $render),)+)+
                _ => Err("unsupported projection or aggregate".into()),
            }
        }
    };
    (@run retained_only; $operation:expr, $render:expr) => {
        Err("unsupported projection or aggregate".into())
    };
    (@run ; $operation:expr, $render:expr) => {
        $operation.map($render).map_err(super::message)
    };
}

entity_selectors!(immediate);
